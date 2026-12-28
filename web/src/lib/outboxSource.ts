// Sumber data Outbox. Utamanya GET /api/outbox. Selama endpoint itu belum ada,
// pesan diambil dari Kasus yang sudah disetujui (CaseDetail.messages) lewat
// lib/api/cases.ts, yang memakai data simulasi bila endpoint Kasus juga belum ada.
// Dengan begitu pesan yang dibuat saat Owner menyetujui Kasus langsung tampil di Outbox.
import { getCaseDetail, listCases, type CaseStatus, type DataSource } from "./api/cases";
import { fetchOutbox, markOutboxSent } from "./api/outbox";
import { isEndpointMissing } from "./outbox";
import type { OutboxMessage } from "./types/followup";

export type OutboxDeps = {
  fetchOutbox: typeof fetchOutbox;
  markOutboxSent: typeof markOutboxSent;
  listCases: typeof listCases;
  getCaseDetail: typeof getCaseDetail;
};

export type OutboxLoad = {
  messages: OutboxMessage[];
  source: DataSource;
  /** true bila pesan dikumpulkan dari Kasus karena /api/outbox belum ada. */
  fromCases: boolean;
};

const defaultDeps: OutboxDeps = { fetchOutbox, markOutboxSent, listCases, getCaseDetail };

/** Kasus yang pesannya sudah sah: setelah Owner menyetujui. */
const APPROVED: CaseStatus[] = ["approved", "awaiting_responses", "done"];

// Penanda terkirim untuk data simulasi. Hanya di memori browser, hilang saat halaman dimuat ulang.
const localSent = new Map<string, string>();

export function resetLocalSent() {
  localSent.clear();
}

export async function loadOutbox(deps: OutboxDeps = defaultDeps, signal?: AbortSignal): Promise<OutboxLoad> {
  try {
    return { messages: await deps.fetchOutbox(signal), source: "api", fromCases: false };
  } catch (error) {
    if (!isEndpointMissing(error)) throw error;
  }

  const list = await deps.listCases(signal);
  const approved = list.data.filter(item => APPROVED.includes(item.status));
  const details = await Promise.all(approved.map(item => deps.getCaseDetail(item.id, signal)));
  const mock = list.source === "mock" || details.some(d => d.source === "mock");

  const messages = details.flatMap(d => d.data.messages).map(m => {
    const sentAt = mock ? localSent.get(m.id) : undefined;
    return sentAt && !m.sent_at ? { ...m, sent_at: sentAt } : m;
  });
  return { messages, source: mock ? "mock" : "api", fromCases: true };
}

/** Data simulasi ditandai di browser saja: ID contoh tidak pernah dikirim ke server. */
export async function markSent(deps: OutboxDeps = defaultDeps, id: string, source: DataSource): Promise<void> {
  if (source === "mock") {
    localSent.set(id, new Date().toISOString());
    return;
  }
  await deps.markOutboxSent(id);
}
