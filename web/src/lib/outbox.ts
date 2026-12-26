// Logika tampilan Outbox. Seashift tidak mengirim pesan sendiri (ADR 0002):
// pengguna membuka wa.me, mengirim manual, lalu menandai pesan terkirim.
import { ApiError } from "./api/client";
import { formatWib } from "./format";
import type { OutboxMessage } from "./types/followup";

export type OutboxFilter = "pending" | "sent" | "all";

export type OutboxRow = {
  id: string;
  name: string;
  kindLabel: string;
  body: string;
  /** null bila tautan dari server bukan tautan WhatsApp https. */
  waUrl: string | null;
  sent: boolean;
  sentLabel: string;
};

const KIND_LABEL: Record<OutboxMessage["kind"], string> = {
  initial: "Pesan awal",
  reminder: "Pengingat",
};

const WA_HOSTS = new Set(["wa.me", "api.whatsapp.com"]);

/** Tautan hanya dipakai bila https ke host WhatsApp, supaya href tidak bisa berisi skema lain. */
export function safeWaUrl(url: string): string | null {
  try {
    const parsed = new URL(url);
    return parsed.protocol === "https:" && WA_HOSTS.has(parsed.hostname) ? url : null;
  } catch {
    return null;
  }
}

/** Pesan yang belum terkirim di atas; urutan dari server dipertahankan di tiap kelompok. */
export function toOutboxRows(messages: OutboxMessage[], now: Date = new Date()): OutboxRow[] {
  const rows = messages.map((m): OutboxRow => ({
    id: m.id,
    name: m.participant_name,
    kindLabel: KIND_LABEL[m.kind] ?? "Pesan",
    body: m.body,
    waUrl: safeWaUrl(m.wa_url),
    sent: m.sent_at !== null,
    sentLabel: m.sent_at ? `Terkirim ${formatWib(m.sent_at, now)}` : "Belum terkirim",
  }));
  return [...rows.filter(r => !r.sent), ...rows.filter(r => r.sent)];
}

export function filterOutbox(rows: OutboxRow[], filter: OutboxFilter): OutboxRow[] {
  if (filter === "all") return rows;
  return rows.filter(r => (filter === "sent" ? r.sent : !r.sent));
}

export function countOutbox(rows: OutboxRow[]): Record<OutboxFilter, number> {
  const sent = rows.filter(r => r.sent).length;
  return { pending: rows.length - sent, sent, all: rows.length };
}

/** Pola tim (CaseListPage): 404, 405 dan 501 berarti backend belum menyediakan endpoint. */
export function isEndpointMissing(error: unknown): boolean {
  return error instanceof ApiError && [404, 405, 501].includes(error.status);
}
