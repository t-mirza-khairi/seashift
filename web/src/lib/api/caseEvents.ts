import type { CaseStatusEvent, TraceStep } from "../types/cases";

/** closed: percobaan sambung ulang habis (mis. sesi berakhir atau server terus menolak). */
export type CaseEventsConnection = "connecting" | "open" | "reconnecting" | "closed";

export type CaseEventsHandlers = {
  onStep(step: TraceStep): void;
  onStatus(event: CaseStatusEvent): void;
  onConnection(state: CaseEventsConnection): void;
};

// Browser hanya menyambung ulang bila koneksi putus. Bila server/proxy menjawab
// non-200 (mis. 502 saat API restart) EventSource berhenti, jadi kita buka lagi.
const MAX_RETRIES = 5;
const retryDelay = (attempt: number) => Math.min(2_000 * 2 ** attempt, 30_000);

/**
 * Berlangganan GET /api/cases/{id}/events. Stream baru memutar ulang semua langkah;
 * duplikat disaring oleh applyStep. Mengembalikan fungsi untuk menutup koneksi.
 */
export function subscribeCaseEvents(caseId: string, handlers: CaseEventsHandlers): () => void {
  const url = `/api/cases/${encodeURIComponent(caseId)}/events`;
  let source: EventSource | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let retries = 0;
  let stopped = false;

  const parse = <T>(event: Event, use: (data: T) => void) => {
    try {
      use(JSON.parse((event as MessageEvent).data) as T);
    } catch {
      // Event rusak diabaikan; langkah berikutnya tetap diterima.
    }
  };

  const open = () => {
    source = new EventSource(url);
    source.onopen = () => {
      retries = 0;
      handlers.onConnection("open");
    };
    source.onerror = () => {
      if (source?.readyState !== EventSource.CLOSED) return handlers.onConnection("reconnecting");
      if (retries >= MAX_RETRIES) return handlers.onConnection("closed");
      handlers.onConnection("reconnecting");
      timer = setTimeout(() => !stopped && open(), retryDelay(retries++));
    };
    source.addEventListener("step", event => parse<TraceStep>(event, handlers.onStep));
    source.addEventListener("status", event => parse<CaseStatusEvent>(event, handlers.onStatus));
  };

  handlers.onConnection("connecting");
  open();

  return () => {
    stopped = true;
    clearTimeout(timer);
    source?.close();
  };
}
