import { describe, expect, it } from "vitest";
import { applyStep, groupTraceRuns, redraftStartedAt, toolLabel } from "./caseTrace";
import type { TraceStep, TraceTool } from "./types/cases";

const step = (
  seq: number,
  tool: TraceTool = "find_affected_trips",
  overrides: Partial<TraceStep> = {},
): TraceStep => ({
  case_id: "3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f0a3b",
  seq,
  tool,
  args_summary: "",
  result_summary: `hasil ${seq}`,
  reason: "",
  at: "2026-12-24T01:00:00Z",
  ...overrides,
});

describe("applyStep", () => {
  it("seq yang terputar ulang setelah reconnect tidak muncul dobel", () => {
    const rows = [1, 2, 2, 3].map(n => step(n)).reduce(applyStep, [] as TraceStep[]);
    expect(rows.map(r => r.seq)).toEqual([1, 2, 3]);
  });

  it("urutan selalu naik menurut seq", () => {
    const rows = [3, 1, 2].map(n => step(n)).reduce(applyStep, [] as TraceStep[]);
    expect(rows.map(r => r.seq)).toEqual([1, 2, 3]);
  });

  it("tidak mengubah array asal", () => {
    const rows = [step(1)];
    applyStep(rows, step(2));
    expect(rows).toHaveLength(1);
  });
});

describe("toolLabel", () => {
  it("tujuh tool memakai teks Indonesia", () => {
    const labels: Record<TraceTool, string> = {
      find_affected_trips: "Mencari Trip Terdampak",
      find_weather_window: "Mencari jendela cuaca",
      check_spare_vessels: "Memeriksa Kapal kosong",
      list_alternative_routes: "Mencari Rute alternatif",
      simulate_cash: "Menghitung Simulasi Kas",
      submit_for_approval: "Menyimpan draf Opsi Trip",
      read_notice: "Membaca Maklumat",
    };
    for (const [tool, label] of Object.entries(labels)) {
      expect(toolLabel(tool as TraceTool)).toBe(label);
    }
  });
});

describe("redraftStartedAt", () => {
  it("mengembalikan jam mulai langkah pertama bila putaran awal belum menyimpan opsi", () => {
    const rows = [
      step(1, "find_affected_trips", { at: "2026-12-24T01:00:00Z" }),
      step(2, "find_weather_window", { at: "2026-12-24T01:02:00Z" }),
    ];
    expect(redraftStartedAt(rows, "draft")).toBe("2026-12-24T01:00:00Z");
  });

  it("mengembalikan null setelah putaran terbaru menyimpan opsi", () => {
    const rows = [
      step(1, "find_affected_trips", { at: "2026-12-24T01:00:00Z" }),
      step(2, "submit_for_approval", {
        args_summary: "2 Opsi Trip",
        result_summary: "2 Opsi Trip tersimpan (status: draft)",
        at: "2026-12-24T01:03:00Z",
      }),
    ];
    expect(redraftStartedAt(rows, "draft")).toBeNull();
  });

  it("mengembalikan jam mulai langkah pertama setelah submit_for_approval sebelumnya", () => {
    const rows = [
      step(1, "find_affected_trips", { at: "2026-12-24T01:00:00Z" }),
      step(2, "submit_for_approval", {
        args_summary: "2 Opsi Trip",
        at: "2026-12-24T01:03:00Z",
      }),
      step(3, "find_affected_trips", { at: "2026-12-24T02:10:00Z" }),
      step(4, "simulate_cash", { at: "2026-12-24T02:11:00Z" }),
    ];
    expect(redraftStartedAt(rows, "draft")).toBe("2026-12-24T02:10:00Z");
  });

  it("submit_for_approval yang gagal tidak dianggap sudah menyimpan opsi", () => {
    const rows = [
      step(1, "find_affected_trips", { at: "2026-12-24T01:00:00Z" }),
      step(2, "submit_for_approval", {
        args_summary: "2 Opsi Trip",
        at: "2026-12-24T01:03:00Z",
      }),
      step(3, "find_affected_trips", { at: "2026-12-24T02:10:00Z" }),
      step(4, "submit_for_approval", {
        args_summary: "argumen/eksekusi gagal",
        result_summary: "options wajib array tidak kosong",
        at: "2026-12-24T02:11:00Z",
      }),
    ];
    expect(redraftStartedAt(rows, "draft")).toBe("2026-12-24T02:10:00Z");
  });

  it("mengembalikan null untuk Kasus Perlu Penanganan Manual dan status non-draf", () => {
    const rows = [step(1, "find_affected_trips", { at: "2026-12-24T01:00:00Z" })];
    expect(redraftStartedAt(rows, "needs_manual_handling")).toBeNull();
    expect(redraftStartedAt(rows, "submitted")).toBeNull();
    expect(redraftStartedAt(rows, "approved")).toBeNull();
    expect(redraftStartedAt(rows, "awaiting_responses")).toBeNull();
    expect(redraftStartedAt(rows, "done")).toBeNull();
    expect(redraftStartedAt(rows, "rejected")).toBe("2026-12-24T01:00:00Z");
  });

  it("mengembalikan null bila belum ada langkah dan mengikuti urutan seq", () => {
    expect(redraftStartedAt([], "draft")).toBeNull();
    const unsorted = [
      step(3, "find_affected_trips", { at: "2026-12-24T02:10:00Z" }),
      step(4, "simulate_cash", { at: "2026-12-24T02:11:00Z" }),
      step(2, "submit_for_approval", { args_summary: "2 Opsi Trip", at: "2026-12-24T01:03:00Z" }),
      step(1, "find_affected_trips", { at: "2026-12-24T01:00:00Z" }),
    ];
    expect(redraftStartedAt(unsorted, "draft")).toBe("2026-12-24T02:10:00Z");
  });
});

describe("groupTraceRuns", () => {
  it("mengembalikan daftar kosong saat belum ada langkah", () => {
    expect(groupTraceRuns([])).toEqual([]);
  });

  it("memulai putaran baru pada tiap langkah find_affected_trips", () => {
    const rows = [
      step(1, "find_affected_trips", { at: "2026-12-24T01:00:00Z", result_summary: "2 trip terdampak" }),
      step(2, "simulate_cash", { at: "2026-12-24T01:01:00Z", result_summary: "Simulasi selesai" }),
      step(3, "submit_for_approval", { at: "2026-12-24T01:02:00Z", result_summary: "Diajukan ke Owner" }),
      step(4, "find_affected_trips", { at: "2026-12-24T03:00:00Z", result_summary: "1 trip terdampak" }),
      step(5, "find_weather_window", { at: "2026-12-24T03:01:00Z", result_summary: "Cuaca tenang besok" }),
    ];

    const runs = groupTraceRuns(rows);
    expect(runs).toHaveLength(2);
    expect(runs[0]).toMatchObject({
      firstSeq: 1,
      runNumber: 1,
      startedAt: "2026-12-24T01:00:00Z",
      summary: "Diajukan ke Owner",
    });
    expect(runs[0].steps.map(s => s.seq)).toEqual([1, 2, 3]);
    expect(runs[1]).toMatchObject({
      firstSeq: 4,
      runNumber: 2,
      startedAt: "2026-12-24T03:00:00Z",
      summary: "Cuaca tenang besok",
    });
    expect(runs[1].steps.map(s => s.seq)).toEqual([4, 5]);
  });

  it("tetap menyimpan langkah yang muncul sebelum find_affected_trips pertama", () => {
    const rows = [
      step(1, "read_notice", { at: "2026-12-24T00:59:00Z", result_summary: "Maklumat dibaca" }),
      step(2, "find_affected_trips", { at: "2026-12-24T01:00:00Z", result_summary: "1 trip terdampak" }),
    ];

    const runs = groupTraceRuns(rows);
    expect(runs).toHaveLength(2);
    expect(runs[0].steps.map(s => s.seq)).toEqual([1]);
    expect(runs[1].steps.map(s => s.seq)).toEqual([2]);
  });

  it("memakai label tool sebagai ringkasan bila result_summary kosong", () => {
    const rows = [
      step(1, "find_affected_trips", { result_summary: "   " }),
    ];

    const runs = groupTraceRuns(rows);
    expect(runs[0].summary).toBe("Mencari Trip Terdampak");
  });

  it("langkah baru dari SSE lewat applyStep masuk ke putaran yang benar", () => {
    let rows: TraceStep[] = [];
    rows = applyStep(rows, step(1, "find_affected_trips", { result_summary: "Putaran 1" }));
    rows = applyStep(rows, step(2, "simulate_cash", { result_summary: "Kas 1" }));
    expect(groupTraceRuns(rows).map(r => r.steps.map(s => s.seq))).toEqual([[1, 2]]);

    // Putaran baru masuk dari SSE
    rows = applyStep(rows, step(3, "find_affected_trips", { result_summary: "Putaran 2" }));
    rows = applyStep(rows, step(4, "check_spare_vessels", { result_summary: "1 kapal kosong" }));
    // Replay duplikat tidak membentuk putaran baru
    rows = applyStep(rows, step(3, "find_affected_trips", { result_summary: "Putaran 2" }));

    const runs = groupTraceRuns(rows);
    expect(runs.map(r => r.steps.map(s => s.seq))).toEqual([[1, 2], [3, 4]]);
    expect(runs[1].summary).toBe("1 kapal kosong");
  });
});
