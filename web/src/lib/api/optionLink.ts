import { apiRequest } from "./client";
import type { Choice, OptionLinkView } from "../types/followup";

const path = (token: string) => `/api/opsi/${encodeURIComponent(token)}`;

/** GET /api/opsi/{token}: publik, tanpa sesi. 404 bila token tidak dikenal. */
export function fetchOptionLink(token: string, signal?: AbortSignal): Promise<OptionLinkView> {
  return apiRequest<OptionLinkView>(path(token), { signal });
}

/** PUT /api/opsi/{token}/choice: 410 setelah Tenggat Jawaban, 422 bila pilihan tidak diizinkan. */
export function submitChoice(token: string, choice: Choice): Promise<void> {
  return apiRequest<void>(path(token) + "/choice", { method: "PUT", body: { choice } });
}
