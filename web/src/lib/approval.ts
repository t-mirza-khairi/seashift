import type { UserRole } from "./api/auth";
import type {
  ApproveCasePayload,
  CaseDetail,
  CaseStatus,
  CaseTripDetail,
} from "./api/cases";

/** Batas karakter teks pesan & catatan penolakan, selaras dengan MAX_TEXT_CHARS di api/src/approval.rs. */
export const MAX_APPROVAL_TEXT_CHARS = 1000;

/**
 * Kasus baru berstatus draft sebelum agen selesai.
 * Selaras dengan require_complete_draft di api/src/approval.rs:
 * setiap Trip aktif di Kasus wajib memiliki minimal satu Opsi Trip.
 */
export function hasCompleteDraft(detail: CaseDetail | null): boolean {
  if (!detail || detail.trips.length === 0) return false;
  return detail.trips.every((trip) => trip.options.length > 0);
}

/** Owner dapat menyetujui atau menolak langsung dari draf maupun setelah diajukan. */
export function canOwnerAct(role: UserRole, status: CaseStatus): boolean {
  return role === "owner" && (status === "draft" || status === "submitted");
}

/** Admin Ops hanya dapat mengajukan Kasus berstatus draf ke Owner. */
export function canAdminSubmit(role: UserRole, status: CaseStatus): boolean {
  return role === "admin_ops" && status === "draft";
}

/** Format ISO/Date menjadi nilai input datetime-local (waktu lokal browser). */
export function toDatetimeLocalValue(iso: string | null, now = new Date()): string {
  const base = iso ? new Date(iso) : new Date(now.getTime() + 24 * 60 * 60 * 1000);
  if (Number.isNaN(base.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${base.getFullYear()}-${pad(base.getMonth() + 1)}-${pad(base.getDate())}T${pad(base.getHours())}:${pad(base.getMinutes())}`;
}

/** Konversi nilai datetime-local ke ISO 8601 UTC untuk dikirim ke backend. */
export function toIsoTimestamp(localValue: string): string {
  const date = new Date(localValue);
  if (Number.isNaN(date.getTime())) return localValue;
  return date.toISOString();
}

/** Selaras dengan validasi backend: Tenggat Jawaban wajib strictly di masa depan. */
export function isFutureDeadline(value: string, now = new Date()): boolean {
  if (!value.trim()) return false;
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) return false;
  return parsed.getTime() > now.getTime();
}

/** Template pesan opsional; bila diisi, panjang setelah trim wajib 1..=1000 karakter. */
export function validateMessageTemplate(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) return null;
  if (Array.from(trimmed).length > MAX_APPROVAL_TEXT_CHARS) {
    return `Teks pesan maksimal ${MAX_APPROVAL_TEXT_CHARS} karakter.`;
  }
  return null;
}

/** Catatan penolakan wajib diisi, panjang setelah trim 1..=1000 karakter. */
export function validateRejectNote(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return "Catatan penolakan wajib diisi.";
  }
  if (Array.from(trimmed).length > MAX_APPROVAL_TEXT_CHARS) {
    return `Catatan penolakan maksimal ${MAX_APPROVAL_TEXT_CHARS} karakter.`;
  }
  return null;
}

/**
 * Susun payload POST /api/cases/{id}/approve secara ketat sesuai ApproveInput
 * (#[serde(deny_unknown_fields)]) di api/src/approval.rs.
 * Nominal tidak pernah disertakan dan message_template kosong dihilangkan.
 */
export function buildApproveBody(
  trips: CaseTripDetail[],
  selectedDecisions: Record<string, string>,
  responseDeadlineLocal: string,
  messageTemplate: string,
): ApproveCasePayload {
  const decisions = trips.map((trip) => ({
    trip_id: trip.trip_id,
    trip_option_id: selectedDecisions[trip.trip_id],
  }));

  const trimmedTemplate = messageTemplate.trim();
  return {
    decisions,
    response_deadline: toIsoTimestamp(responseDeadlineLocal),
    ...(trimmedTemplate.length > 0 ? { message_template: trimmedTemplate } : {}),
  };
}
