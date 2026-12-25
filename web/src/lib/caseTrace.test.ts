import { describe, expect, it } from "vitest";
import { applyStep, toolLabel } from "./caseTrace";
import type { TraceStep, TraceTool } from "./types/cases";

const step = (seq: number, tool: TraceTool = "find_affected_trips"): TraceStep => ({
  case_id: "3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f0a3b",
  seq,
  tool,
  args_summary: "",
  result_summary: `hasil ${seq}`,
  reason: "",
  at: "2026-12-24T01:00:00Z",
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
      submit_for_approval: "Mengajukan ke Owner",
      read_notice: "Membaca Maklumat",
    };
    for (const [tool, label] of Object.entries(labels)) {
      expect(toolLabel(tool as TraceTool)).toBe(label);
    }
  });
});
