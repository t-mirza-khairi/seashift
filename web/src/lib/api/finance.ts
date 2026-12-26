import { apiRequest } from "./client";
import type { RefundObligation, Voucher } from "../types/followup";

/** GET /api/refund-obligations */
export function fetchRefundObligations(signal?: AbortSignal): Promise<RefundObligation[]> {
  return apiRequest<RefundObligation[]>("/api/refund-obligations", { signal });
}

/** POST /api/refund-obligations/{id}/paid: hanya Owner (403 untuk Admin Ops). */
export function markRefundPaid(id: string): Promise<void> {
  return apiRequest<void>(`/api/refund-obligations/${encodeURIComponent(id)}/paid`, { method: "POST" });
}

/** GET /api/vouchers */
export function fetchVouchers(signal?: AbortSignal): Promise<Voucher[]> {
  return apiRequest<Voucher[]>("/api/vouchers", { signal });
}
