// Salinan skema tindak lanjut Kasus dari docs/openapi.yml (#25, #26). Rupiah = bilangan bulat.
import type { TripOptionKind } from "./cases";

export type { OutboxMessage } from "./cases";

/** Pilihan Peserta */
export type Choice = "join" | "voucher" | "refund";

/** GET /api/opsi/{token}: hanya data milik Peserta pemegang token. */
export type OptionLinkView = {
  first_name: string;
  decision: { kind: TripOptionKind; new_departure_at: string | null };
  allowed_choices: Choice[];
  refund_amount: number;
  voucher_amount: number;
  deadline: string;
  current_choice: Choice | null;
  /** true jika pilihan diisi Pilihan Bawaan saat tenggat, bukan oleh Peserta. */
  is_default: boolean;
};

export type RefundObligation = {
  id: string;
  case_id: string;
  participant_name: string;
  amount: number;
  paid_at: string | null;
};

export type Voucher = {
  code: string;
  participant_name: string;
  amount: number;
  /** Tanggal (YYYY-MM-DD) */
  valid_until: string;
};
