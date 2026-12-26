import { apiRequest } from "./client";
import type { OutboxMessage } from "../types/followup";

/** GET /api/outbox: pesan untuk dikirim manual lewat wa.me. */
export function fetchOutbox(signal?: AbortSignal): Promise<OutboxMessage[]> {
  return apiRequest<OutboxMessage[]>("/api/outbox", { signal });
}

/** POST /api/outbox/{id}/sent: tandai pesan sudah dikirim manual. */
export function markOutboxSent(id: string): Promise<void> {
  return apiRequest<void>(`/api/outbox/${encodeURIComponent(id)}/sent`, { method: "POST" });
}
