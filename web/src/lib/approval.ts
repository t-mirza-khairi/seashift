import type { UserRole } from "./api/auth";
import { VESSEL_TYPE_LABELS } from "./api/master";
import { formatShortDay, formatTripTime } from "./format";
import {
  DEFAULT_MESSAGE_TEMPLATE,
  formatDateTimeId,
  type AffectedReason,
  type ApproveCasePayload,
  type CaseDetail,
  type CaseStatus,
  type CaseTripDetail,
  type TripOption,
  type TripOptionKind,
} from "./api/cases";

/** Batas karakter teks pesan & catatan penolakan, selaras dengan MAX_TEXT_CHARS di api/src/approval.rs. */
export const MAX_APPROVAL_TEXT_CHARS = 1000;

const HOUR_MS = 60 * 60 * 1000;
const MINUTE_MS = 60 * 1000;
const DEFAULT_DEADLINE_HOURS = 24;
const DEFAULT_BUFFER_BEFORE_DEPARTURE_HOURS = 2;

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

/** Subjudul halaman persetujuan sesuai wewenang peran. */
export function approvalSubtitle(role: UserRole): string {
  if (role === "owner") {
    return "Tinjau Opsi Trip dan Simulasi Kas, lalu pilih dan sahkan Keputusan Trip.";
  }
  return "Tinjau Opsi Trip dan Simulasi Kas, lalu ajukan Kasus draf ke Owner.";
}

const waveMeterFormat = new Intl.NumberFormat("id-ID", {
  maximumFractionDigits: 2,
});

function formatWaveMeters(meters: number): string {
  return `${waveMeterFormat.format(meters)} m`;
}

/** Nama atau tujuan utama Trip di kepala kartu approval. */
export function tripHeading(trip: CaseTripDetail, index: number): string {
  const route = trip.route_name?.trim();
  if (route) return route;
  const destNames = (trip.destinations ?? [])
    .map((dest) => dest.name.trim())
    .filter(Boolean);
  if (destNames.length > 0) return destNames.join(" – ");
  return `Trip #${index + 1}`;
}

function formatSingleReason(
  reason: AffectedReason,
  destinationMap: Map<string, string>,
): string {
  switch (reason.kind) {
    case "wave":
      return `Gelombang ${formatWaveMeters(reason.wave_max_m)} di ${reason.sea_area_name} (batas Kapal ${formatWaveMeters(reason.vessel_max_wave_m)})`;
    case "notice_destination": {
      const name = destinationMap.get(reason.destination_id);
      return name
        ? `Maklumat Pelayaran menutup ${name}`
        : "Maklumat Pelayaran menutup Destinasi pada Rute ini";
    }
    case "notice_vessel_type":
      return `Maklumat Pelayaran menutup Kapal ${VESSEL_TYPE_LABELS[reason.vessel_type]}`;
  }
}

/** Ubah daftar alasan terdampak dari Pemicu menjadi kalimat singkat unik untuk Owner. */
export function formatAffectedReasons(trip: CaseTripDetail): string[] {
  if (!trip.reasons || trip.reasons.length === 0) return [];
  const destinationMap = new Map(
    (trip.destinations ?? []).map((dest) => [dest.id, dest.name]),
  );
  const seen = new Set<string>();
  const labels: string[] = [];
  for (const reason of trip.reasons) {
    const text = formatSingleReason(reason, destinationMap);
    if (!seen.has(text)) {
      seen.add(text);
      labels.push(text);
    }
  }
  return labels;
}

/** Judul singkat Opsi Trip yang disusun dari data terstruktur, bukan ringkasan bebas agen. */
export function optionTitle(trip: CaseTripDetail, option: TripOption): string {
  const originalDay = formatShortDay(trip.departure_at);
  const keepDay = originalDay ? `, tetap ${originalDay}` : "";

  switch (option.kind) {
    case "swap_vessel": {
      const vessel = option.new_vessel_name?.trim();
      return vessel ? `Ganti ke ${vessel}${keepDay}` : `Ganti Kapal${keepDay}`;
    }
    case "reroute": {
      const route = option.new_route_name?.trim();
      if (!route) return `Alih Rute${keepDay}`;
      const label = /^rute\b/i.test(route) ? route : `Rute ${route}`;
      return `Alih ke ${label}${keepDay}`;
    }
    case "postpone": {
      if (!option.new_departure_at) return "Tunda keberangkatan";
      const nextDay = formatShortDay(option.new_departure_at);
      if (!nextDay) return "Tunda keberangkatan";
      return `Tunda ke ${nextDay}, ${formatTripTime(option.new_departure_at)}`;
    }
    case "cancel":
      return "Batalkan Trip";
  }
}

function selectedOption(
  trip: CaseTripDetail,
  selectedDecisions: Record<string, string>,
): TripOption | null {
  const chosenId = selectedDecisions[trip.trip_id] ?? trip.decision;
  if (!chosenId) return null;
  return trip.options.find((opt) => opt.id === chosenId) ?? null;
}

const CANCEL_MESSAGE_TEMPLATE =
  "Halo {nama}, terkait kondisi cuaca atau pelayaran, Trip Anda terpaksa kami batalkan. Silakan pilih voucher atau refund melalui Tautan Opsi.";

const POSTPONE_MESSAGE_TEMPLATE =
  "Halo {nama}, terkait kondisi cuaca atau pelayaran, Trip Anda dijadwalkan ulang sesuai Keputusan Trip. Silakan pilih opsi Anda (ikut, voucher, atau refund) melalui Tautan Opsi.";

const ADJUSTED_MESSAGE_TEMPLATE =
  "Halo {nama}, terkait kondisi cuaca atau pelayaran, ada penyesuaian pada Trip Anda sesuai Keputusan Trip. Silakan pilih opsi Anda (ikut, voucher, atau refund) melalui Tautan Opsi.";

/** Pesan bawaan Outbox yang menyesuaikan Keputusan Trip terpilih agar tidak keliru saat Trip dibatalkan. */
export function defaultMessageTemplate(
  trips: CaseTripDetail[],
  selectedDecisions: Record<string, string>,
): string {
  if (trips.length === 0) return DEFAULT_MESSAGE_TEMPLATE;

  const effectiveKinds: Array<TripOptionKind | null> = trips.map((trip) => {
    const chosen = selectedOption(trip, selectedDecisions);
    if (chosen) return chosen.kind;
    const onlyCancel =
      trip.options.length > 0 && trip.options.every((opt) => opt.kind === "cancel");
    return onlyCancel ? "cancel" : null;
  });

  if (effectiveKinds.every((kind) => kind === "cancel")) {
    return CANCEL_MESSAGE_TEMPLATE;
  }
  if (effectiveKinds.some((kind) => kind === null || kind === "cancel")) {
    return DEFAULT_MESSAGE_TEMPLATE;
  }
  if (effectiveKinds.every((kind) => kind === "postpone")) {
    return POSTPONE_MESSAGE_TEMPLATE;
  }
  return ADJUSTED_MESSAGE_TEMPLATE;
}

export interface NextCaseStep {
  text: string;
  target?: "persetujuan" | "outbox";
  label?: string;
}

/** Langkah berikutnya di detail Kasus; null bila status sudah punya penjelasan sendiri. */
export function nextCaseStep(role: UserRole, detail: CaseDetail): NextCaseStep | null {
  switch (detail.status) {
    case "needs_manual_handling":
      return null;
    case "rejected":
      return { text: "Kasus ditolak Owner. Menunggu agen menyusun ulang Opsi Trip." };
    case "approved":
    case "awaiting_responses":
      return {
        text: "Kasus sudah disetujui. Kirim pesan ke Peserta lewat Outbox.",
        target: "outbox",
        label: "Buka Outbox",
      };
    case "done":
      return {
        text: "Kasus selesai. Riwayat pesan ke Peserta ada di Outbox.",
        target: "outbox",
        label: "Buka Outbox",
      };
  }

  if (detail.trips.length === 0) {
    return { text: "Menunggu agen menemukan Trip Terdampak." };
  }
  if (!hasCompleteDraft(detail)) {
    const missing = detail.trips.filter((trip) => trip.options.length === 0).length;
    return {
      text: `Menunggu agen menyusun Opsi Trip untuk ${missing} dari ${detail.trips.length} Trip.`,
    };
  }
  if (canOwnerAct(role, detail.status)) {
    return {
      text: "Opsi Trip sudah lengkap dan menunggu keputusan Anda.",
      target: "persetujuan",
      label: "Tinjau & putuskan",
    };
  }
  if (canAdminSubmit(role, detail.status)) {
    return {
      text: "Opsi Trip sudah lengkap. Ajukan Kasus agar Owner dapat memutuskan.",
      target: "persetujuan",
      label: "Ajukan ke Owner",
    };
  }
  return { text: "Kasus sudah diajukan dan menunggu keputusan Owner." };
}

/**
 * Inisialisasi pilihan keputusan dari detail Kasus.
 * Hanya mengisi keputusan yang sudah tersimpan; tidak pernah otomatis memilih opsi pertama.
 */
export function initialSelectedDecisions(detail: CaseDetail): Record<string, string> {
  const decisions: Record<string, string> = {};
  for (const trip of detail.trips) {
    if (trip.decision) {
      decisions[trip.trip_id] = trip.decision;
    }
  }
  return decisions;
}

/**
 * Keberangkatan efektif untuk satu Opsi Trip, selaras dengan aturan #101:
 * - postpone: jadwal baru (fallback ke jadwal semula bila kosong)
 * - swap_vessel / reroute: jadwal semula
 * - cancel: tidak membatasi Tenggat Jawaban
 */
export function effectiveDepartureForOption(
  trip: CaseTripDetail,
  option: TripOption,
): string | null {
  switch (option.kind) {
    case "postpone":
      return option.new_departure_at ?? trip.departure_at;
    case "swap_vessel":
    case "reroute":
      return trip.departure_at;
    case "cancel":
      return null;
  }
}

function pickEarliestIso(candidates: Array<string | null | undefined>): string | null {
  let bestIso: string | null = null;
  let bestMs = Number.POSITIVE_INFINITY;
  for (const iso of candidates) {
    if (!iso) continue;
    const ms = Date.parse(iso);
    if (!Number.isNaN(ms) && ms < bestMs) {
      bestMs = ms;
      bestIso = iso;
    }
  }
  return bestIso;
}

/**
 * Keberangkatan efektif paling dekat berdasarkan opsi yang dipilih Owner (atau keputusan tersimpan).
 * Mengembalikan null bila tidak ada opsi pembatas (misalnya semua Trip dibatalkan atau belum dipilih).
 */
export function earliestEffectiveDeparture(
  trips: CaseTripDetail[],
  selectedDecisions: Record<string, string>,
): string | null {
  const candidates: Array<string | null> = [];
  for (const trip of trips) {
    const option = selectedOption(trip, selectedDecisions);
    if (!option) continue;
    candidates.push(effectiveDepartureForOption(trip, option));
  }
  return pickEarliestIso(candidates);
}

/**
 * Keberangkatan efektif paling dekat untuk menghitung tenggat bawaan sebelum semua opsi dipilih:
 * memakai opsi yang sudah dipilih bila ada, atau opsi non-batal paling dekat pada Trip yang belum dipilih.
 */
function earliestDefaultLimit(
  trips: CaseTripDetail[],
  selectedDecisions: Record<string, string>,
): string | null {
  const candidates: Array<string | null> = [];
  for (const trip of trips) {
    const option = selectedOption(trip, selectedDecisions);
    if (option) {
      candidates.push(effectiveDepartureForOption(trip, option));
      continue;
    }
    const tripPotential = pickEarliestIso(
      trip.options.map((opt) => effectiveDepartureForOption(trip, opt)),
    );
    candidates.push(tripPotential);
  }
  return pickEarliestIso(candidates);
}

/** Format ISO/Date menjadi nilai input datetime-local (waktu lokal browser). */
export function toDatetimeLocalValue(iso: string | null, now = new Date()): string {
  const base = iso ? new Date(iso) : new Date(now.getTime() + DEFAULT_DEADLINE_HOURS * HOUR_MS);
  if (Number.isNaN(base.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${base.getFullYear()}-${pad(base.getMonth() + 1)}-${pad(base.getDate())}T${pad(base.getHours())}:${pad(base.getMinutes())}`;
}

/**
 * Hitung nilai awal input datetime-local untuk Tenggat Jawaban.
 * Selalu di masa depan dan lebih awal dari keberangkatan efektif paling dekat bila ada.
 */
export function defaultResponseDeadline(
  trips: CaseTripDetail[],
  selectedDecisions: Record<string, string>,
  savedDeadline: string | null = null,
  now = new Date(),
): string {
  const limitIso = earliestDefaultLimit(trips, selectedDecisions);
  const limitMs = limitIso ? Date.parse(limitIso) : Number.NaN;
  const hasLimit = !Number.isNaN(limitMs);

  if (savedDeadline && isFutureDeadline(savedDeadline, now)) {
    const savedMs = Date.parse(savedDeadline);
    if (!hasLimit || savedMs < limitMs) {
      return toDatetimeLocalValue(savedDeadline, now);
    }
  }

  let targetMs = now.getTime() + DEFAULT_DEADLINE_HOURS * HOUR_MS;
  if (hasLimit && targetMs >= limitMs) {
    const bufferedMs = limitMs - DEFAULT_BUFFER_BEFORE_DEPARTURE_HOURS * HOUR_MS;
    if (bufferedMs > now.getTime()) {
      targetMs = bufferedMs;
    } else if (limitMs > now.getTime() + MINUTE_MS) {
      const midMs = Math.floor((now.getTime() + limitMs) / 2 / MINUTE_MS) * MINUTE_MS;
      targetMs = midMs > now.getTime() && midMs < limitMs ? midMs : limitMs - MINUTE_MS;
    } else {
      return "";
    }
  }

  return toDatetimeLocalValue(new Date(targetMs).toISOString(), now);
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

/**
 * Validasi Tenggat Jawaban terhadap waktu sekarang dan keberangkatan efektif paling dekat.
 * Mengembalikan pesan galat (dengan batas waktu dalam WIB) atau null bila valid.
 */
export function validateResponseDeadline(
  value: string,
  earliestDepartureIso: string | null,
  now = new Date(),
): string | null {
  if (!value.trim()) {
    return "Tenggat Jawaban wajib diisi.";
  }
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) {
    return "Format Tenggat Jawaban tidak valid.";
  }
  if (parsed.getTime() <= now.getTime()) {
    return "Tenggat Jawaban harus di masa depan.";
  }
  if (earliestDepartureIso) {
    const limitMs = Date.parse(earliestDepartureIso);
    if (!Number.isNaN(limitMs) && parsed.getTime() >= limitMs) {
      return `Tenggat Jawaban harus lebih awal dari keberangkatan efektif paling dekat (${formatDateTimeId(earliestDepartureIso)}).`;
    }
  }
  return null;
}

export interface OptionCashComparison {
  totalBurden: number;
  delta: number;
  status: "single" | "equal" | "lowest" | "higher";
}

/**
 * Bandingkan beban kas (kas keluar + Biaya Vendor hangus) tiap Opsi Trip pada
 * skenario campuran perkiraan terhadap opsi paling hemat dalam Trip yang sama.
 */
export function compareTripOptions(
  options: ReadonlyArray<TripOption>,
): Map<string, OptionCashComparison> {
  const result = new Map<string, OptionCashComparison>();
  if (options.length === 0) return result;

  const burdens = options.map((option) => ({
    id: option.id,
    totalBurden:
      option.cash_simulation.mixed.out + option.cash_simulation.mixed.vendor_lost,
  }));

  if (burdens.length === 1) {
    result.set(burdens[0].id, {
      totalBurden: burdens[0].totalBurden,
      delta: 0,
      status: "single",
    });
    return result;
  }

  let minBurden = Number.POSITIVE_INFINITY;
  let maxBurden = Number.NEGATIVE_INFINITY;
  for (const item of burdens) {
    if (item.totalBurden < minBurden) minBurden = item.totalBurden;
    if (item.totalBurden > maxBurden) maxBurden = item.totalBurden;
  }

  const allEqual = minBurden === maxBurden;
  for (const item of burdens) {
    const delta = item.totalBurden - minBurden;
    result.set(item.id, {
      totalBurden: item.totalBurden,
      delta,
      status: allEqual ? "equal" : delta === 0 ? "lowest" : "higher",
    });
  }
  return result;
}

/** Ringkasan rentang kas keluar lintas skenario Simulasi Kas untuk dialog konfirmasi. */
export interface CashOutRange {
  minOut: number;
  mixedOut: number;
  maxOut: number;
}

export function summarizeApprovalCashOut(
  trips: CaseTripDetail[],
  selectedDecisions: Record<string, string>,
): CashOutRange {
  let allJoinOut = 0;
  let mixedOut = 0;
  let allRefundOut = 0;

  for (const trip of trips) {
    const option = selectedOption(trip, selectedDecisions);
    if (!option) continue;
    allJoinOut += option.cash_simulation.all_join.out;
    mixedOut += option.cash_simulation.mixed.out;
    allRefundOut += option.cash_simulation.all_refund.out;
  }

  return {
    minOut: Math.min(allJoinOut, mixedOut, allRefundOut),
    mixedOut,
    maxOut: Math.max(allJoinOut, mixedOut, allRefundOut),
  };
}

/** Alasan tombol "Setujui Kasus" dinonaktifkan agar selalu terlihat jelas oleh Owner. */
export function approveBlockReason(params: {
  draftComplete: boolean;
  totalTrips: number;
  decidedCount: number;
  deadlineError: string | null;
  messageError: string | null;
  submitting?: boolean;
}): string | null {
  if (params.submitting) return null;
  if (!params.draftComplete) {
    return "Draf Opsi Trip belum lengkap untuk semua Trip.";
  }
  if (params.totalTrips === 0) {
    return "Belum ada Trip Terdampak pada Kasus ini.";
  }
  if (params.decidedCount < params.totalTrips) {
    const remaining = params.totalTrips - params.decidedCount;
    return `Pilih Keputusan Trip untuk ${remaining} Trip yang tersisa sebelum menyetujui.`;
  }
  if (params.deadlineError) {
    return params.deadlineError;
  }
  if (params.messageError) {
    return params.messageError;
  }
  return null;
}

/** Hitung badge menu Persetujuan di sidebar sesuai peran. */
export function countPendingApprovals(
  cases: ReadonlyArray<{ id: string; status: CaseStatus }>,
  role: UserRole,
  completeDraftIds: ReadonlySet<string>,
): number {
  return cases.filter((item) => {
    if (role === "owner") {
      return (
        item.status === "submitted" ||
        item.status === "needs_manual_handling" ||
        (item.status === "draft" && completeDraftIds.has(item.id))
      );
    }
    return item.status === "draft";
  }).length;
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
