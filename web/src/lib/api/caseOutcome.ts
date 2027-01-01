import { apiRequest } from "./client";

/**
 * GET /api/cases/{id}/outcome (#161 query, #162 endpoint).
 * Semua uang dalam integer rupiah. Selisih nyata vs simulasi dihitung di frontend.
 */
export interface CaseOutcome {
  case_id: string;
  /** true selama masih ada Peserta yang belum menjawab. */
  provisional: boolean;
  answers: {
    join: number;
    voucher: number;
    refund: number;
    /** Peserta yang belum menjawab. */
    pending: number;
    /** Bagian dari join/voucher/refund yang terisi otomatis dari Pilihan Bawaan. */
    defaulted: number;
  };
  money: {
    /** Total Kewajiban Refund ditambah biaya tambahan Rute untuk Trip yang punya Peserta ikut. */
    actual_out: number;
    /** Skenario campuran dari Opsi Trip yang dipilih (cash_simulation.mixed.out). */
    simulated_mixed_out: number;
  };
  refund: {
    total: number;
    paid: number;
  };
  /** Total nilai Voucher; tidak dijumlahkan ke uang keluar. */
  voucher_total: number;
  opened_at: string;
  approved_at: string;
}

/** 404 `not_found` bila Kasus milik Operator lain; 409 `not_approved` sebelum disetujui. */
export function getCaseOutcome(caseId: string, signal?: AbortSignal): Promise<CaseOutcome> {
  return apiRequest<CaseOutcome>(`/api/cases/${encodeURIComponent(caseId)}/outcome`, { signal });
}
