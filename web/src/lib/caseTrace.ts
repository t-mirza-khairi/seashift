import type { CaseStatus, TraceStep, TraceTool } from "./types/cases";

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
  submit_for_approval: "Menyimpan draf Opsi Trip",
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

// shortcut: mendeteksi gagal dari teks args_summary backend (api/src/agent/mod.rs); ganti ke field boolean di SSE TraceStep bila kontrak backend berubah.
const FAILED_TOOL_ARGS = "argumen/eksekusi gagal";

export function isFailedStep(step: TraceStep): boolean {
  return step.args_summary === FAILED_TOOL_ARGS;
}

export function isDraftSavedStep(step: TraceStep): boolean {
  return step.tool === "submit_for_approval" && !isFailedStep(step);
}

/**
 * Waktu mulai (ISO) putaran agen terbaru yang belum menyimpan Opsi Trip,
 * atau null bila opsi sudah tersimpan atau Kasus tidak sedang disusun agen.
 */
export function redraftStartedAt(
  steps: readonly TraceStep[],
  status: CaseStatus,
): string | null {
  if ((status !== "draft" && status !== "rejected") || steps.length === 0) return null;
  const ordered = [...steps].sort((a, b) => a.seq - b.seq);
  let lastSaved = -1;
  for (let i = ordered.length - 1; i >= 0; i--) {
    if (isDraftSavedStep(ordered[i])) {
      lastSaved = i;
      break;
    }
  }
  return ordered[lastSaved + 1]?.at ?? null;
}
