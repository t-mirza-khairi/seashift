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

export type TraceRun = {
  firstSeq: number;
  runNumber: number;
  startedAt: string;
  summary: string;
  steps: TraceStep[];
};

export function groupTraceRuns(rows: TraceStep[]): TraceRun[] {
  const groups: TraceStep[][] = [];

  for (const row of rows) {
    if (groups.length === 0 || row.tool === "find_affected_trips") {
      groups.push([row]);
    } else {
      groups[groups.length - 1].push(row);
    }
  }

  return groups.map((steps, index) => {
    const first = steps[0];
    const last = steps[steps.length - 1];
    return {
      firstSeq: first.seq,
      runNumber: index + 1,
      startedAt: first.at,
      summary: last.result_summary.trim() || toolLabel(last.tool),
      steps,
    };
  });
}

export function toolLabel(tool: TraceTool): string {
  return TOOL[tool] ?? "Langkah agen";
}
