import type { LatestWeatherResponse, WeatherWarning } from "../api/weather";
import { KNOWN_SEA_AREAS, type Destination, type Route, type Trip, type Vessel } from "../api/master";
import type { WeatherCardData, WeatherSlide } from "../types/dashboard";
import { formatWib } from "../format";

type Status = Pick<WeatherCardData, "statusLabel" | "statusTone">;

// Kategori sesuai api/src/weather.rs (wave_max_m).
const CATEGORY: Record<string, Status> = {
  sedang: { statusLabel: "Gelombang sedang", statusTone: "warning" },
  tinggi: { statusLabel: "Gelombang tinggi", statusTone: "danger" },
  sangat_tinggi: { statusLabel: "Gelombang sangat tinggi", statusTone: "danger" },
  ekstrem: { statusLabel: "Gelombang ekstrem", statusTone: "danger" },
};
const UNKNOWN: Status = { statusLabel: "Peringatan gelombang", statusTone: "warning" };

const CATEGORY_WAVE_MAX: Record<string, number> = {
  sedang: 2.5,
  tinggi: 4.0,
  sangat_tinggi: 6.0,
  ekstrem: 9.0,
};

const meters = new Intl.NumberFormat("id-ID", { maximumFractionDigits: 2 });

/** Label Indonesia untuk kategori peringatan BMKG. */
export function warningLabel(category: string): string {
  return (CATEGORY[category] ?? UNKNOWN).statusLabel;
}

/** Tone warna badge untuk kategori peringatan BMKG. */
export function warningTone(category: string): "warning" | "danger" {
  const tone = (CATEGORY[category] ?? UNKNOWN).statusTone;
  return tone === "danger" ? "danger" : "warning";
}

const MARITIME_PREFIX_RE = /^(?:perairan|laut|selat|samudra|teluk)\s+/;

/**
 * Gabungkan peringatan duplikat per Perairan dengan mengambil gelombang tertinggi.
 * Perairan aktif diprioritaskan di urutan pertama, diikuti gelombang tertinggi lalu abjad.
 */
export function dedupeWarningsByArea(
  warnings: readonly WeatherWarning[],
  currentSeaArea?: string,
): WeatherWarning[] {
  const byArea = new Map<string, WeatherWarning>();
  for (const w of warnings) {
    const prev = byArea.get(w.sea_area_name);
    if (!prev || w.wave_max_m > prev.wave_max_m) {
      byArea.set(w.sea_area_name, w);
    }
  }

  const activeNorm = currentSeaArea ? normalizeSeaAreaName(currentSeaArea) : "";
  return Array.from(byArea.values()).sort((a, b) => {
    const aCurrent = activeNorm !== "" && normalizeSeaAreaName(a.sea_area_name) === activeNorm;
    const bCurrent = activeNorm !== "" && normalizeSeaAreaName(b.sea_area_name) === activeNorm;
    if (aCurrent !== bCurrent) return aCurrent ? -1 : 1;
    if (b.wave_max_m !== a.wave_max_m) return b.wave_max_m - a.wave_max_m;
    return a.sea_area_name.localeCompare(b.sea_area_name, "id");
  });
}

function searchMatchRank(seaAreaName: string, query: string): number {
  const norm = normalizeSeaAreaName(seaAreaName);
  const core = norm.replace(MARITIME_PREFIX_RE, "");

  if (core.startsWith(query)) return 0;
  if (norm.startsWith(query)) return 1;
  if (norm.split(" ").some((word) => word.startsWith(query))) return 2;
  if (query.length >= 2 && norm.includes(query)) return 3;
  return -1;
}

/**
 * Filter daftar peringatan BMKG secara instan berdasarkan nama perairan.
 * Mengutamakan awalan nama wilayah inti (mis. ketik "S" -> Sabang, "A" -> Aceh).
 */
export function filterWeatherWarnings(
  warnings: readonly WeatherWarning[],
  query: string,
): WeatherWarning[] {
  const q = normalizeSeaAreaName(query);
  if (!q) return [...warnings];

  return warnings
    .map((warning, index) => ({
      warning,
      index,
      rank: searchMatchRank(warning.sea_area_name, q),
    }))
    .filter((item) => item.rank >= 0)
    .sort((a, b) => (a.rank !== b.rank ? a.rank - b.rank : a.index - b.index))
    .map((item) => item.warning);
}

/** Hitung daftar nomor halaman (dengan null sebagai penanda ellipsis) untuk pagination. */
export function buildPageNumbers(currentPage: number, totalPages: number): Array<number | null> {
  if (totalPages <= 1) return [1];
  if (totalPages <= 5) {
    return Array.from({ length: totalPages }, (_, i) => i + 1);
  }

  const pages: Array<number | null> = [1];
  const start = Math.max(2, currentPage - 1);
  const end = Math.min(totalPages - 1, currentPage + 1);

  if (start > 2) pages.push(null);
  for (let p = start; p <= end; p++) pages.push(p);
  if (end < totalPages - 1) pages.push(null);
  pages.push(totalPages);

  return pages;
}

/** Batas atas gelombang (meter) untuk kategori BMKG sesuai api/src/weather.rs. */
export function waveMaxForCategory(category: string): number | null {
  return CATEGORY_WAVE_MAX[category] ?? null;
}

/** "Maks. 2,5 m" */
export function formatWaveMax(wave_max_m: number): string {
  return `Maks. ${meters.format(wave_max_m)} m`;
}

/** Normalisasi nama perairan agar perbedaan tanda hubung/spasi/kapitalisasi tetap cocok. */
export function normalizeSeaAreaName(name: string): string {
  return name
    .toLowerCase()
    .replace(/[-–—_/]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

export function resolveSeaAreaName(
  code: string,
  knownAreas: readonly { code: string; name: string }[] = KNOWN_SEA_AREAS,
): string {
  const trimmed = code.trim();
  const found = knownAreas.find((area) => area.code === trimmed);
  return found ? found.name : trimmed;
}

/** Cari peringatan terberat untuk satu atau beberapa nama perairan. */
export function findWorstWarning(
  warnings: WeatherWarning[],
  seaAreas: string | string[],
): WeatherWarning | null {
  const targets = (Array.isArray(seaAreas) ? seaAreas : [seaAreas])
    .map(normalizeSeaAreaName)
    .filter(Boolean);
  if (targets.length === 0) return null;

  return warnings
    .filter((w) => targets.includes(normalizeSeaAreaName(w.sea_area_name)))
    .reduce<WeatherWarning | null>(
      (top, w) => (top === null || w.wave_max_m > top.wave_max_m ? w : top),
      null,
    );
}

/** Ubah snapshot BMKG dari backend menjadi isi kartu cuaca untuk satu Perairan. */
export function toWeatherCardData(
  res: LatestWeatherResponse,
  seaArea: string,
  now: Date = new Date(),
): WeatherCardData {
  const base = {
    seaArea,
    windSpeed: null,
    source: "BMKG",
    fetched_at: res.fetched_at,
    stale: res.stale,
    warnings: res.warnings,
  };

  if (res.fetched_at === null) {
    return {
      ...base,
      stale: true,
      statusLabel: "Belum ada data BMKG",
      statusTone: "normal",
      waveHeight: "—",
      updatedAt: "Menunggu data pertama",
    };
  }

  const updatedAt = `Data per ${formatWib(res.fetched_at, now)}`;
  const worst = findWorstWarning(res.warnings, seaArea);

  if (worst === null) {
    return {
      ...base,
      statusLabel: "Tidak ada peringatan menurut data",
      statusTone: "normal",
      waveHeight: "—",
      updatedAt,
    };
  }

  return {
    ...base,
    ...(CATEGORY[worst.category] ?? UNKNOWN),
    waveHeight: formatWaveMax(worst.wave_max_m),
    updatedAt,
  };
}

export interface BuildSlidesInput {
  weather: LatestWeatherResponse;
  trips: Trip[];
  routes: Route[];
  vessels: Vessel[];
  destinations: Destination[];
  now?: Date;
}

/**
 * Bangun daftar slide kartu cuaca berdasarkan Trip aktif milik Operator.
 * Bila Operator memiliki banyak Trip, tiap Trip mendapat satu slide cuaca BMKG
 * sesuai perairan destinasinya agar dashboard bisa bergantian menampilkannya.
 */
export function buildTripWeatherSlides(input: BuildSlidesInput): WeatherSlide[] {
  const { weather, trips, routes, vessels, destinations } = input;
  const now = input.now ?? new Date();
  const routeMap = new Map(routes.map((r) => [r.id, r]));
  const vesselMap = new Map(vessels.map((v) => [v.id, v]));
  const destMap = new Map(destinations.map((d) => [d.id, d]));

  const activeTrips = [...trips]
    .filter((t) => t.status !== "cancelled")
    .sort((a, b) => Date.parse(a.departure_at) - Date.parse(b.departure_at));

  if (activeTrips.length > 0) {
    return activeTrips.map((trip) => {
      const route = routeMap.get(trip.route_id);
      const vessel = vesselMap.get(trip.vessel_id);
      const tripDests = (route?.destination_ids ?? [])
        .map((id) => destMap.get(id))
        .filter((d): d is Destination => Boolean(d));

      const areaCodes = Array.from(new Set(tripDests.map((d) => d.sea_area_code)));
      const areaNames = Array.from(new Set(areaCodes.map((code) => resolveSeaAreaName(code))));
      const primaryArea = areaNames[0] ?? "Perairan belum ditetapkan";

      const worst = findWorstWarning(weather.warnings, areaNames);
      const card = toWeatherCardData(weather, worst?.sea_area_name ?? primaryArea, now);
      const affectedByWave =
        worst !== null && vessel !== undefined && worst.wave_max_m > vessel.max_wave_m;

      return {
        ...card,
        id: `trip-${trip.id}`,
        tripId: trip.id,
        tripName: route?.name ?? "Trip terjadwal",
        vesselName: vessel?.name,
        vesselMaxWaveM: vessel?.max_wave_m,
        departureAt: trip.departure_at,
        departureLabel: formatWib(trip.departure_at, now),
        seaAreaCode: areaCodes[0],
        affectedByWave,
      };
    });
  }

  // Belum ada Trip aktif: tampilkan perairan dari Destinasi yang sudah didaftarkan Operator.
  const destAreaCodes = Array.from(new Set(destinations.map((d) => d.sea_area_code)));
  if (destAreaCodes.length > 0) {
    return destAreaCodes.map((code) => {
      const areaName = resolveSeaAreaName(code);
      return {
        ...toWeatherCardData(weather, areaName, now),
        id: `area-${code}`,
        seaAreaCode: code,
      };
    });
  }

  // Belum ada Trip maupun Destinasi: tampilkan ringkasan snapshot BMKG tanpa nama perairan dummy.
  const uniqueAreaCount = new Set(weather.warnings.map((w) => w.sea_area_name)).size;
  const fallbackArea =
    weather.warnings.length > 0
      ? weather.warnings[0].sea_area_name
      : "Belum ada Trip atau Destinasi";
  const card = toWeatherCardData(weather, fallbackArea, now);
  return [
    {
      ...card,
      id: "bmkg-summary",
      seaArea:
        uniqueAreaCount > 0
          ? `${uniqueAreaCount} perairan berperingatan BMKG`
          : "Pemantauan Cuaca BMKG",
    },
  ];
}
