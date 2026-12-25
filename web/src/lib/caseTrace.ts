import type { TraceStep, TraceTool } from "./types/cases";

/**
 * Tambahkan satu langkah agen. Browser memutar ulang event setelah reconnect
 * (Last-Event-ID), jadi seq yang sudah ada diabaikan dan urutan selalu naik.
 */
export function applyStep(rows: TraceStep[], step: TraceStep): TraceStep[] {
  if (rows.some(row => row.seq === step.seq)) return rows;
  return [...rows, step].sort((a, b) => a.seq - b.seq);
}

const TOOL: Record<TraceTool, string> = {
  find_affected_trips: "Mencari Trip Terdampak",
  find_weather_window: "Mencari jendela cuaca",
  check_spare_vessels: "Memeriksa Kapal kosong",
  list_alternative_routes: "Mencari Rute alternatif",
  simulate_cash: "Menghitung Simulasi Kas",
  submit_for_approval: "Mengajukan ke Owner",
  read_notice: "Membaca Maklumat",
};

export function toolLabel(tool: TraceTool): string {
  return TOOL[tool] ?? "Langkah agen";
}
