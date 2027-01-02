import { ApiError } from "../api/client";
import { subscribeCaseEvents } from "../api/caseEvents";
import {
  getCaseDetail,
  listCases,
  type CaseSummary as ApiCaseSummary,
  type TriggerKind,
} from "../api/cases";
import { hasCompleteDraft } from "../approval";
import {
  KNOWN_SEA_AREAS,
  listDestinations,
  listRoutes,
  listSeaAreas,
  listTrips,
  listVessels,
  type Destination,
  type Route,
  type SeaArea,
  type Trip,
  type Vessel,
} from "../api/master";
import type { StormSeaAreaOption } from "../api/triggers";
import type { LatestWeatherResponse } from "../api/weather";
import { caseCode, caseStatusLabel, triggerKindLabel } from "../caseLabels";
import { applyStep, isFailedStep, toolLabel } from "../caseTrace";
import { routes as navRoutes } from "../config/navigation";
import { formatWib } from "../format";
import { loadParticipantCounts } from "../tripList";
import {
  buildTripWeatherSlides,
  findWorstWarning,
  formatWaveMax,
  resolveSeaAreaName,
  warningLabel,
} from "../mappers/weather";
import type { TraceStep } from "../types/cases";
import type {
  ActivityState,
  CaseSummary,
  NotificationItem,
  SearchEntry,
  TraceRow,
  TripRow,
  WeatherSlide,
} from "../types/dashboard";

// Sama dengan HORIZON_HOURS di api/src/affected.rs.
const HORIZON_MS = 72 * 60 * 60 * 1000;

// Server langsung memutar ulang langkah lama setelah tersambung; lewat jeda ini Kasus memang belum punya langkah.
const REPLAY_WAIT_MS = 1_000;

function lastUpdatedAt(item: ApiCaseSummary): number {
  return Date.parse(item.last_trigger_at ?? item.created_at);
}

function caseIcon(kind: TriggerKind): "storm" | "document" | "waves" {
  if (kind === "storm_simulation") return "storm";
  if (kind === "sailing_notice") return "document";
  return "waves";
}

function caseBadgeTone(status: ApiCaseSummary["status"]): "warning" | "info" | "success" {
  if (status === "done") return "success";
  if (status === "approved" || status === "awaiting_responses") return "info";
  return "warning";
}

function toDashboardCase(item: ApiCaseSummary, now: Date): CaseSummary {
  const lastTriggerAt = item.last_trigger_at ?? item.created_at;
  return {
    id: item.id,
    title: triggerKindLabel(item.trigger_kind),
    tripCount: item.trip_count,
    tripNames: item.trip_names,
    nextDepartureLabel: item.next_departure_at ? formatWib(item.next_departure_at, now) : null,
    lastTriggerLabel: formatWib(lastTriggerAt, now),
    dateLabel: formatWib(item.created_at, now),
    statusLabel: caseStatusLabel(item.status),
    statusTone: caseBadgeTone(item.status),
    icon: caseIcon(item.trigger_kind),
    status: item.status,
  };
}

export type DashboardResource = {
  readonly state: "loading" | "ready" | "error";
  readonly error: string | null;
  readonly trips: Trip[];
  readonly routes: Route[];
  readonly vessels: Vessel[];
  readonly destinations: Destination[];
  readonly participantCounts: Record<string, number>;
  readonly apiCases: ApiCaseSummary[];
  readonly completeDraftIds: ReadonlySet<string>;
  readonly activities: TraceRow[];
  readonly activityState: ActivityState;
  readonly latestCaseId: string | null;
  load(signal?: AbortSignal): Promise<void>;
  /** Ikuti langkah agen satu Kasus lewat SSE; mengembalikan fungsi untuk menutup koneksi. */
  watchActivities(caseId: string): () => void;
  recordOpenedCase(id: string, triggerKind: TriggerKind): void;
  buildTripRows(weather: LatestWeatherResponse | null, includeCancelled?: boolean): TripRow[];
  buildCaseRows(): CaseSummary[];
  buildWeatherSlides(weather: LatestWeatherResponse | null): WeatherSlide[];
  buildSeaAreaOptions(weather: LatestWeatherResponse | null): StormSeaAreaOption[];
  buildSearchEntries(weather: LatestWeatherResponse | null): SearchEntry[];
  buildNotifications(weather: LatestWeatherResponse | null): NotificationItem[];
};

export function createDashboardResource(): DashboardResource {
  let state = $state<DashboardResource["state"]>("loading");
  let error = $state<string | null>(null);
  let trips = $state<Trip[]>([]);
  let routesList = $state<Route[]>([]);
  let vessels = $state<Vessel[]>([]);
  let destinations = $state<Destination[]>([]);
  let seaAreas = $state<SeaArea[]>([...KNOWN_SEA_AREAS]);
  let participantCounts = $state<Record<string, number>>({});
  let apiCases = $state<ApiCaseSummary[]>([]);
  let completeDraftIds = $state<Set<string>>(new Set());
  let sessionCases = $state<ApiCaseSummary[]>([]);
  let steps = $state.raw<TraceStep[]>([]);
  let activityState = $state<ActivityState>("ready");
  const activities = $derived<TraceRow[]>(
    steps.map((step) => ({
      case_id: step.case_id,
      seq: step.seq,
      at: step.at,
      title: toolLabel(step.tool),
      result_summary: step.result_summary,
      failed: isFailedStep(step),
    })),
  );
  const latestCaseId = $derived(
    mergedCases().reduce<ApiCaseSummary | null>(
      (latest, item) => (latest && lastUpdatedAt(latest) >= lastUpdatedAt(item) ? latest : item),
      null,
    )?.id ?? null,
  );

  async function load(signal?: AbortSignal) {
    state = "loading";
    error = null;
    try {
      const [t, r, v, d, areas] = await Promise.all([
        listTrips(signal),
        listRoutes(signal),
        listVessels(signal),
        listDestinations(signal),
        listSeaAreas(signal).catch(() => [] as SeaArea[]),
      ]);
      trips = t;
      routesList = r;
      vessels = v;
      destinations = d;
      if (areas.length > 0) seaAreas = areas;

      // Ambil jumlah peserta asli per Trip secara paralel.
      participantCounts = await loadParticipantCounts(t.map((trip) => trip.id), signal);

      // Ambil daftar Kasus dari server; bila endpoint belum terpasang (404/405/501), tampilkan kosong.
      try {
        const res = await listCases(signal);
        apiCases = res.data;
        const draftIds = res.data
          .filter((item) => item.status === "draft")
          .map((item) => item.id);
        const readyIds = new Set<string>();
        await Promise.all(
          draftIds.map(async (id) => {
            try {
              const detailRes = await getCaseDetail(id, signal);
              if (hasCompleteDraft(detailRes.data)) {
                readyIds.add(id);
              }
            } catch {
              // Abaikan kegagalan per-Kasus agar dashboard tetap termuat.
            }
          }),
        );
        completeDraftIds = readyIds;
      } catch (e) {
        if (
          e instanceof ApiError &&
          (e.status === 404 || e.status === 405 || e.status === 501)
        ) {
          apiCases = [];
          completeDraftIds = new Set();
        } else if (e instanceof ApiError && e.code === "aborted") {
          return;
        } else {
          apiCases = [];
          completeDraftIds = new Set();
        }
      }

      state = "ready";
    } catch (e) {
      if (e instanceof ApiError && e.code === "aborted") return;
      error = e instanceof ApiError ? e.message : "Data dashboard gagal dimuat.";
      state = "error";
    }
  }

  function watchActivities(caseId: string): () => void {
    let replayTimer: ReturnType<typeof setTimeout> | undefined;
    steps = [];
    activityState = "loading";
    const close = subscribeCaseEvents(caseId, {
      onStep: (step) => {
        steps = applyStep(steps, step);
        activityState = "ready";
      },
      onStatus: () => {},
      onConnection: (connection) => {
        clearTimeout(replayTimer);
        if (connection === "open") {
          replayTimer = setTimeout(() => (activityState = "ready"), REPLAY_WAIT_MS);
        } else if (connection === "closed") {
          activityState = "error";
        }
      },
    });
    return () => {
      clearTimeout(replayTimer);
      close();
      steps = [];
      activityState = "ready";
    };
  }

  function recordOpenedCase(id: string, triggerKind: TriggerKind) {
    if (apiCases.some((c) => c.id === id) || sessionCases.some((c) => c.id === id)) {
      return;
    }
    const openedAt = new Date().toISOString();
    sessionCases = [
      {
        id,
        status: "draft",
        trigger_kind: triggerKind,
        trip_count: trips.filter((t) => t.status !== "cancelled").length,
        last_trigger_at: openedAt,
        created_at: openedAt,
      },
      ...sessionCases,
    ];
  }

  function mergedCases(): ApiCaseSummary[] {
    const seen = new Set<string>();
    const combined: ApiCaseSummary[] = [];
    for (const item of [...apiCases, ...sessionCases]) {
      if (!seen.has(item.id)) {
        seen.add(item.id);
        combined.push(item);
      }
    }
    return combined;
  }

  function buildTripRows(weather: LatestWeatherResponse | null, includeCancelled = false): TripRow[] {
    const now = new Date();
    const routeMap = new Map(routesList.map((r) => [r.id, r]));
    const vesselMap = new Map(vessels.map((v) => [v.id, v]));
    const destMap = new Map(destinations.map((d) => [d.id, d]));

    return [...trips]
      .filter((t) => includeCancelled || t.status !== "cancelled")
      .sort((a, b) => Date.parse(a.departure_at) - Date.parse(b.departure_at))
      .map((trip, index) => {
        const route = routeMap.get(trip.route_id);
        const vessel = vesselMap.get(trip.vessel_id);
        const tripDests = (route?.destination_ids ?? [])
          .map((id) => destMap.get(id))
          .filter((d): d is Destination => Boolean(d));
        const areaNames = tripDests.map((d) => resolveSeaAreaName(d.sea_area_code));
        const worst = weather ? findWorstWarning(weather.warnings, areaNames) : null;
        const untilDeparture = Date.parse(trip.departure_at) - now.getTime();
        // shortcut: masa berlaku peringatan dan Maklumat belum dicek, ganti saat API mengirim status terdampak.
        const affected =
          trip.status !== "cancelled" &&
          untilDeparture >= 0 &&
          untilDeparture <= HORIZON_MS &&
          worst !== null &&
          vessel !== undefined &&
          worst.wave_max_m > vessel.max_wave_m;

        return {
          id: trip.id,
          name: route?.name ?? "Trip terjadwal",
          vessel: vessel?.name ?? "Kapal belum diatur",
          departure_at: trip.departure_at,
          date: formatWib(trip.departure_at, now),
          passengers: participantCounts[trip.id] ?? 0,
          affected,
          photo: (index % 4) as 0 | 1 | 2 | 3,
        };
      });
  }

  function buildCaseRows(): CaseSummary[] {
    const now = new Date();
    return mergedCases().map((item) => toDashboardCase(item, now));
  }

  function buildWeatherSlides(weather: LatestWeatherResponse | null): WeatherSlide[] {
    if (!weather) return [];
    return buildTripWeatherSlides({
      weather,
      trips,
      routes: routesList,
      vessels,
      destinations,
    });
  }

  function buildSeaAreaOptions(weather: LatestWeatherResponse | null): StormSeaAreaOption[] {
    const destMap = new Map(destinations.map((d) => [d.id, d]));
    const routeMap = new Map(routesList.map((r) => [r.id, r]));
    const tripCountByName = new Map<string, number>();

    for (const trip of trips) {
      if (trip.status === "cancelled") continue;
      const route = routeMap.get(trip.route_id);
      const areaNames = new Set(
        (route?.destination_ids ?? [])
          .map((id) => destMap.get(id)?.sea_area_code)
          .filter((c): c is string => Boolean(c))
          .map((code) => resolveSeaAreaName(code, seaAreas)),
      );
      for (const areaName of areaNames) {
        tripCountByName.set(areaName, (tripCountByName.get(areaName) ?? 0) + 1);
      }
    }

    const byName = new Map<string, StormSeaAreaOption>();
    for (const area of [...seaAreas, ...KNOWN_SEA_AREAS]) {
      if (!byName.has(area.name)) {
        byName.set(area.name, {
          code: area.code,
          name: area.name,
          tripCount: tripCountByName.get(area.name) ?? 0,
        });
      }
    }
    for (const d of destinations) {
      const name = resolveSeaAreaName(d.sea_area_code, seaAreas);
      if (!byName.has(name)) {
        byName.set(name, {
          code: d.sea_area_code,
          name,
          tripCount: tripCountByName.get(name) ?? 0,
        });
      }
    }
    for (const w of weather?.warnings ?? []) {
      const name = w.sea_area_name.trim();
      if (name && !byName.has(name)) {
        byName.set(name, {
          code: name,
          name,
          tripCount: tripCountByName.get(name) ?? 0,
        });
      }
    }

    return Array.from(byName.values()).sort((a, b) => {
      const tripDiff = (b.tripCount ?? 0) - (a.tripCount ?? 0);
      if (tripDiff !== 0) return tripDiff;
      return a.name.localeCompare(b.name, "id");
    });
  }

  function buildSearchEntries(weather: LatestWeatherResponse | null): SearchEntry[] {
    const caseRows = buildCaseRows();
    const tripRows = buildTripRows(weather);
    return [
      ...caseRows.map((item) => ({
        label: `Kasus ${caseCode(item.id)} · ${item.title}`,
        detail: `${item.statusLabel} · ${item.tripCount} Trip`,
        path: `${navRoutes["pusat-ai"]}/${item.id}`,
      })),
      ...tripRows.map((item) => ({
        label: item.name,
        detail: `${item.vessel} · ${item.date}`,
        path: `${navRoutes["daftar-trip"]}/${item.id}`,
      })),
    ];
  }

  function buildNotifications(weather: LatestWeatherResponse | null): NotificationItem[] {
    const items: NotificationItem[] = [];
    const slides = buildWeatherSlides(weather);
    const warnedAreas = new Set<string>();

    for (const slide of slides) {
      if (slide.statusTone === "normal" || warnedAreas.has(slide.seaArea)) continue;
      warnedAreas.add(slide.seaArea);
      const worst = weather ? findWorstWarning(weather.warnings, slide.seaArea) : null;
      items.push({
        id: `weather-${slide.seaArea}`,
        label: `${slide.statusLabel} di ${slide.seaArea}`,
        detail: worst ? `${warningLabel(worst.category)} (${formatWaveMax(worst.wave_max_m)})` : slide.waveHeight,
        path: navRoutes["cuaca-maklumat"],
        tone: slide.statusTone === "danger" ? "danger" : "warning",
      });
    }

    for (const c of buildCaseRows().slice(0, 3)) {
      items.push({
        id: `case-${c.id}`,
        label: c.title,
        detail: `${c.statusLabel} · ${c.dateLabel}`,
        path: `${navRoutes["pusat-ai"]}/${c.id}`,
        tone: c.status === "needs_manual_handling" ? "danger" : "info",
      });
    }

    return items;
  }

  return {
    get state() { return state; },
    get error() { return error; },
    get trips() { return trips; },
    get routes() { return routesList; },
    get vessels() { return vessels; },
    get destinations() { return destinations; },
    get participantCounts() { return participantCounts; },
    get apiCases() { return apiCases; },
    get completeDraftIds() { return completeDraftIds; },
    get activities() { return activities; },
    get activityState() { return activityState; },
    get latestCaseId() { return latestCaseId; },
    load,
    watchActivities,
    recordOpenedCase,
    buildTripRows,
    buildCaseRows,
    buildWeatherSlides,
    buildSeaAreaOptions,
    buildSearchEntries,
    buildNotifications,
  };
}
