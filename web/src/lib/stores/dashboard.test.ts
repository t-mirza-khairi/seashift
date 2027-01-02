import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { LatestWeatherResponse } from "../api/weather";
import { createDashboardResource } from "./dashboard.svelte";

const { responses } = vi.hoisted(() => ({ responses: {} as Record<string, unknown> }));

vi.mock("../api/client", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../api/client")>()),
  apiRequest: async (path: string) => responses[path] ?? [],
}));

const NOW = Date.parse("2027-01-07T00:00:00Z");
const HOUR = 60 * 60 * 1000;

const weather: LatestWeatherResponse = {
  fetched_at: "2027-01-07T00:00:00Z",
  stale: false,
  warnings: [{ sea_area_name: "Perairan Sabang Banda Aceh", category: "sedang", wave_max_m: 2.5 }],
};

async function isAffected(msFromNow: number, maxWaveM = 1.25) {
  responses["/api/vessels"] = [
    { id: "v1", name: "KM Uji", vessel_type: "open_deck", capacity: 20, max_wave_m: maxWaveM },
  ];
  responses["/api/destinations"] = [{ id: "d1", name: "Pulau Rubiah", sea_area_code: "P.A.04" }];
  responses["/api/routes"] = [
    { id: "r1", name: "Snorkeling Rubiah", destination_ids: ["d1"], extra_cost: 0 },
  ];
  responses["/api/trips"] = [
    {
      id: "t1",
      route_id: "r1",
      vessel_id: "v1",
      departure_at: new Date(NOW + msFromNow).toISOString(),
      status: "scheduled",
      vendor_costs: [],
    },
  ];
  const dashboard = createDashboardResource();
  await dashboard.load();
  const rows = dashboard.buildTripRows(weather);
  expect(rows).toHaveLength(1);
  return rows[0].affected;
}

describe("label Terdampak pada buildTripRows", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it.each([
    ["sudah berangkat", -1, false],
    ["berangkat sekarang", 0, true],
    ["tepat 72 jam lagi", 72 * HOUR, true],
    ["lewat 72 jam", 72 * HOUR + 1, false],
  ])("Trip %s", async (_label, msFromNow, expected) => {
    expect(await isAffected(msFromNow)).toBe(expected);
  });

  it("Kapal yang tahan gelombang tidak terdampak walau dalam 72 jam", async () => {
    expect(await isAffected(24 * HOUR, 2.5)).toBe(false);
  });
});

it("menyertakan Trip batal hanya bila diminta, tanpa label Terdampak", async () => {
  await isAffected(HOUR);
  const [trip] = responses["/api/trips"] as { status: string; departure_at: string }[];
  trip.status = "cancelled";
  trip.departure_at = new Date(Date.now() + HOUR).toISOString();
  const dashboard = createDashboardResource();
  await dashboard.load();

  expect(dashboard.buildTripRows(weather)).toEqual([]);
  expect(dashboard.buildTripRows(weather, true)).toMatchObject([{ id: "t1", affected: false }]);
});

describe("buildSearchEntries untuk Kasus", () => {
  afterEach(() => {
    delete responses["/api/cases"];
  });

  it("menemukan Kasus lewat kode KAS dan kata Kasus", async () => {
    responses["/api/vessels"] = [];
    responses["/api/destinations"] = [];
    responses["/api/routes"] = [];
    responses["/api/trips"] = [];
    responses["/api/cases"] = [
      {
        id: "3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f61e5",
        status: "submitted",
        trigger_kind: "storm_simulation",
        trip_count: 2,
        created_at: "2027-01-07T03:37:00Z",
      },
    ];

    const dashboard = createDashboardResource();
    await dashboard.load();
    const entries = dashboard.buildSearchEntries(null);
    const search = (q: string) =>
      entries.filter((item) =>
        `${item.label} ${item.detail}`.toLowerCase().includes(q.toLowerCase().trim()),
      );

    expect(search("KAS-61E5")).toHaveLength(1);
    expect(search("kas-61e5")).toHaveLength(1);
    expect(search("Kasus")).toHaveLength(1);
    expect(search("Kasus KAS-61E5")).toHaveLength(1);
    expect(search("Simulasi Badai")).toHaveLength(1);
    expect(search("KAS-61E5")[0].path).toBe(
      "/dashboard/kasus/3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f61e5",
    );
  });

  it("buildCaseRows meneruskan nama Trip, keberangkatan terdekat, dan waktu Pemicu terakhir", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
    try {
      responses["/api/vessels"] = [];
      responses["/api/destinations"] = [];
      responses["/api/routes"] = [];
      responses["/api/trips"] = [];
      responses["/api/cases"] = [
        {
          id: "3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f61e5",
          status: "submitted",
          trigger_kind: "bmkg_warning",
          trip_count: 3,
          trip_names: ["Snorkeling Rubiah", "Diving Rondo", "Sabang Explorer"],
          next_departure_at: "2027-01-08T01:00:00Z",
          last_trigger_at: "2027-01-07T04:15:00Z",
          created_at: "2027-01-06T03:00:00Z",
        },
      ];

      const dashboard = createDashboardResource();
      await dashboard.load();
      const [row] = dashboard.buildCaseRows();

      expect(row.tripNames).toEqual(["Snorkeling Rubiah", "Diving Rondo", "Sabang Explorer"]);
      expect(row.nextDepartureLabel).toBe("8 Jan, 08.00 WIB");
      expect(row.lastTriggerLabel).toBe("11.15 WIB");
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("aktivitas agen di Dashboard", () => {
  class FakeEventSource {
    static readonly CLOSED = 2;
    static last: FakeEventSource;
    readyState = 1;
    closed = false;
    onopen: (() => void) | null = null;
    onerror: (() => void) | null = null;
    private listeners: Record<string, (event: { data: string }) => void> = {};
    constructor(readonly url: string) {
      FakeEventSource.last = this;
    }
    addEventListener(type: string, listener: (event: { data: string }) => void) {
      this.listeners[type] = listener;
    }
    step(seq: number, tool: string, args_summary = "ok") {
      const at = "2027-01-07T00:00:00Z";
      const data = { case_id: "baru", seq, tool, args_summary, result_summary: `hasil ${seq}`, reason: "", at };
      this.listeners.step({ data: JSON.stringify(data) });
    }
    close() {
      this.closed = true;
    }
  }

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("EventSource", FakeEventSource);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    delete responses["/api/cases"];
  });

  it("memilih Kasus yang terakhir diperbarui, bukan yang terakhir dibuat", async () => {
    const base = { status: "draft", trigger_kind: "bmkg_warning", trip_count: 1 };
    responses["/api/cases"] = [
      { ...base, id: "dibuat-terakhir", created_at: "2027-01-06T00:00:00Z" },
      { ...base, id: "baru", created_at: "2027-01-05T00:00:00Z", last_trigger_at: "2027-01-07T00:00:00Z" },
    ];
    const dashboard = createDashboardResource();
    expect(dashboard.latestCaseId).toBeNull();
    await dashboard.load();
    expect(dashboard.latestCaseId).toBe("baru");
  });

  it("mengisi langkah dari SSE, menandai yang gagal, lalu menutup koneksi", () => {
    const dashboard = createDashboardResource();
    const stop = dashboard.watchActivities("baru");
    const source = FakeEventSource.last;
    expect(source.url).toBe("/api/cases/baru/events");
    expect(dashboard.activityState).toBe("loading");

    source.onopen?.();
    source.step(3, "find_affected_trips");
    source.step(5, "simulate_cash", "argumen/eksekusi gagal");
    source.step(3, "find_affected_trips");
    expect(dashboard.activityState).toBe("ready");
    expect(dashboard.activities).toMatchObject([
      { seq: 3, title: "Mencari Trip Terdampak", result_summary: "hasil 3", failed: false },
      { seq: 5, title: "Menghitung Simulasi Kas", failed: true },
    ]);

    stop();
    expect(source.closed).toBe(true);
    expect(dashboard.activities).toEqual([]);
  });

  it("membedakan Kasus tanpa langkah dari koneksi yang gagal", () => {
    const dashboard = createDashboardResource();
    dashboard.watchActivities("baru");
    FakeEventSource.last.onopen?.();
    expect(dashboard.activityState).toBe("loading");
    vi.advanceTimersByTime(1_000);
    expect(dashboard.activityState).toBe("ready");

    dashboard.watchActivities("baru");
    for (let i = 0; i < 6; i++) {
      FakeEventSource.last.readyState = FakeEventSource.CLOSED;
      FakeEventSource.last.onerror?.();
      vi.advanceTimersByTime(60_000);
    }
    expect(dashboard.activityState).toBe("error");
  });
});
