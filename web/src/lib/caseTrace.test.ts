import { describe, expect, it } from "vitest";
import { applyStep, redraftStartedAt, toolLabel } from "./caseTrace";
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
