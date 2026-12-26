// Logika tampilan Kewajiban Refund dan Voucher. Seashift hanya mencatat (ADR 0002):
// Owner mentransfer refund di luar sistem lalu menandainya lunas; voucher hanya dicatat.
import type { UserRole } from "./api/auth";
import { formatRupiah, formatWib } from "./format";
import type { RefundObligation, Voucher } from "./types/followup";

export type RefundRow = {
  id: string;
  name: string;
  amount: number;
  amountLabel: string;
  paid: boolean;
  paidLabel: string;
};

export type VoucherRow = {
  code: string;
  name: string;
  amountLabel: string;
  validUntilLabel: string;
  expired: boolean;
};

const todayWib = new Intl.DateTimeFormat("en-CA", { timeZone: "Asia/Jakarta", dateStyle: "short" });
// valid_until berupa tanggal tanpa jam; dibaca sebagai tanggal UTC supaya tidak bergeser.
const dateLabel = new Intl.DateTimeFormat("id-ID", { timeZone: "UTC", day: "numeric", month: "short", year: "numeric" });

/** Yang belum lunas di atas; urutan dari server dipertahankan di tiap kelompok. */
export function toRefundRows(items: RefundObligation[], now: Date = new Date()): RefundRow[] {
  const rows = items.map((r): RefundRow => ({
    id: r.id,
    name: r.participant_name,
    amount: r.amount,
    amountLabel: formatRupiah(r.amount),
    paid: r.paid_at !== null,
    paidLabel: r.paid_at ? `Lunas ${formatWib(r.paid_at, now)}` : "Belum lunas",
  }));
  return [...rows.filter(r => !r.paid), ...rows.filter(r => r.paid)];
}

export function refundSummary(rows: RefundRow[]) {
  const unpaid = rows.filter(r => !r.paid);
  const unpaidTotal = unpaid.reduce((sum, r) => sum + r.amount, 0);
  return { unpaidCount: unpaid.length, unpaidTotal, unpaidTotalLabel: formatRupiah(unpaidTotal) };
}

/** Hanya Owner yang menandai lunas; backend juga menolak Admin Ops dengan 403. */
export function canMarkPaid(role: UserRole): boolean {
  return role === "owner";
}

/** Voucher masih berlaku sampai akhir hari valid_until menurut WIB. */
export function toVoucherRows(items: Voucher[], now: Date = new Date()): VoucherRow[] {
  const today = todayWib.format(now);
  return items.map(v => ({
    code: v.code,
    name: v.participant_name,
    amountLabel: formatRupiah(v.amount),
    validUntilLabel: dateLabel.format(new Date(v.valid_until + "T00:00:00Z")).replace(/[\u00a0\u202f]/g, " "),
    expired: v.valid_until < today,
  }));
}
