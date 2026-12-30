import { ApiError } from "./api/client";
import { formatRupiah, formatWib } from "./format";
import type { Choice, OptionLinkView } from "./types/followup";
import type { TripOptionKind } from "./types/cases";

/** Model tampilan halaman Tautan Opsi untuk Peserta. */
export type OptionLinkModel = {
  firstName: string;
  headline: string;
  detail: string | null;
  deadlineLabel: string;
  closed: boolean;
  current: Choice | null;
  /** Kosong setelah tenggat: halaman hanya menampilkan pilihan final. */
  choices: { value: Choice; label: string; description: string }[];
  finalLabel: string | null;
};

// Kalimat sederhana untuk Peserta. Tidak pernah menyebut trip "aman".
const HEADLINE: Record<TripOptionKind, string> = {
  postpone: "Trip Anda ditunda.",
  swap_vessel: "Trip Anda tetap berangkat dengan kapal pengganti.",
  reroute: "Trip Anda tetap berangkat dengan rute lain.",
  cancel: "Trip Anda dibatalkan.",
};

export const CHOICE_LABEL: Record<Choice, string> = {
  join: "Ikut",
  voucher: "Ambil voucher",
  refund: "Refund",
};

/** Nama pilihan untuk kalimat hasil akhir. CHOICE_LABEL dipakai sebagai label tombol. */
const CHOICE_NAME: Record<Choice, string> = {
  join: "Ikut",
  voucher: "Voucher",
  refund: "Refund",
};

export function toOptionLinkModel(view: OptionLinkView, now: Date = new Date()): OptionLinkModel {
  // Pilihan Bawaan yang sudah diterapkan mengunci pilihan, walau jam perangkat Peserta tertinggal.
  const closed = view.is_default || new Date(view.deadline).getTime() <= now.getTime();
  const description: Record<Choice, string> = {
    join: "Tetap ikut dengan perubahan ini.",
    voucher: `Voucher senilai ${formatRupiah(view.voucher_amount)} untuk Trip berikutnya.`,
    refund: `Uang kembali ${formatRupiah(view.refund_amount)}, ditransfer oleh Operator.`,
  };

  return {
    firstName: view.first_name,
    headline: HEADLINE[view.decision.kind],
    detail: view.decision.new_departure_at ? `Jadwal baru: ${formatWib(view.decision.new_departure_at, now)}` : null,
    deadlineLabel: formatWib(view.deadline, now),
    closed,
    current: view.current_choice,
    choices: closed
      ? []
      : view.allowed_choices.map(value => ({ value, label: CHOICE_LABEL[value], description: description[value] })),
    finalLabel: !closed
      ? null
      : view.current_choice === null
        ? "Tenggat sudah lewat. Pilihan Bawaan dari Operator sedang diterapkan."
        : view.is_default
          ? `Anda tidak memilih sebelum tenggat. Pilihan Bawaan dari Operator berlaku: ${CHOICE_NAME[view.current_choice]}`
          : `Pilihan final Anda: ${CHOICE_NAME[view.current_choice]}`,
  };
}

/**
 * Tombol Kirim pilihan aktif bila Peserta sudah memilih,
 * dan pilihannya berbeda dari yang sudah tersimpan di server.
 */
export function canSubmitChoice(draft: Choice | null, saved: Choice | null): boolean {
  return draft !== null && draft !== saved;
}

export function optionErrorMessage(error: ApiError): string {
  if (error.status === 404) return "Tautan tidak ditemukan atau sudah tidak berlaku.";
  if (error.status === 410) return "Tenggat Jawaban sudah lewat. Pilihan tidak bisa diubah lagi.";
  if (error.status === 422) return "Pilihan ini tidak tersedia untuk Anda.";
  if (error.status === 409 && error.code === "refund_paid") {
    return "Refund Anda sudah ditransfer oleh Operator, jadi pilihan tidak bisa diganti lagi. Hubungi Operator jika ada pertanyaan.";
  }
  return error.message;
}
