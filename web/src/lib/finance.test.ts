import { describe, expect, it } from "vitest";
import { canMarkPaid, refundSummary, toRefundRows, toVoucherRows } from "./finance";
import type { RefundObligation, Voucher } from "./types/followup";

const refund = (over: Partial<RefundObligation>): RefundObligation => ({
  id: "r1",
  case_id: "c1",
  participant_name: "Sari Dewi",
  amount: 1250000,
  paid_at: null,
  ...over,
});

const voucher = (over: Partial<Voucher>): Voucher => ({
  code: "WEH-7K2P",
  participant_name: "Ayu Lestari",
  amount: 1500000,
  valid_until: "2027-03-31",
  ...over,
});

describe("toRefundRows", () => {
  it("memetakan refund yang belum lunas", () => {
    const [row] = toRefundRows([refund({})]);
    expect(row).toMatchObject({
      id: "r1",
      name: "Sari Dewi",
      amountLabel: "Rp1.250.000",
      paid: false,
      paidLabel: "Belum lunas",
    });
  });

  it("menampilkan waktu lunas dalam WIB", () => {
    const [row] = toRefundRows(
      [refund({ paid_at: "2026-12-26T01:00:00Z" })],
      new Date("2026-12-26T05:00:00Z"),
    );
    expect(row.paid).toBe(true);
    expect(row.paidLabel).toBe("Lunas 08.00 WIB");
  });

  it("menaruh yang belum lunas di atas, urutan asli dipertahankan", () => {
    const rows = toRefundRows([
      refund({ id: "a", paid_at: "2026-12-26T01:00:00Z" }),
      refund({ id: "b" }),
      refund({ id: "c" }),
    ]);
    expect(rows.map(r => r.id)).toEqual(["b", "c", "a"]);
  });
});

describe("refundSummary", () => {
  it("menjumlahkan hanya yang belum lunas", () => {
    const rows = toRefundRows([
      refund({ id: "a", amount: 1250000 }),
      refund({ id: "b", amount: 750000 }),
      refund({ id: "c", amount: 900000, paid_at: "2026-12-26T01:00:00Z" }),
    ]);
    expect(refundSummary(rows)).toEqual({ unpaidCount: 2, unpaidTotal: 2000000, unpaidTotalLabel: "Rp2.000.000" });
  });

  it("nol bila semua lunas atau kosong", () => {
    expect(refundSummary([])).toEqual({ unpaidCount: 0, unpaidTotal: 0, unpaidTotalLabel: "Rp0" });
  });
});

describe("canMarkPaid", () => {
  it("hanya Owner yang boleh menandai lunas", () => {
    expect(canMarkPaid("owner")).toBe(true);
    expect(canMarkPaid("admin_ops")).toBe(false);
  });
});

describe("toVoucherRows", () => {
  it("memetakan kode, nilai dan masa berlaku", () => {
    const [row] = toVoucherRows([voucher({})], new Date("2026-12-26T05:00:00Z"));
    expect(row).toMatchObject({
      code: "WEH-7K2P",
      name: "Ayu Lestari",
      amountLabel: "Rp1.500.000",
      validUntilLabel: "31 Mar 2027",
      expired: false,
    });
  });

  it("masih berlaku pada hari terakhirnya menurut WIB", () => {
    // 30 Mar 2027 pukul 23.00 UTC = 31 Mar 2027 pukul 06.00 WIB
    const [row] = toVoucherRows([voucher({})], new Date("2027-03-30T23:00:00Z"));
    expect(row.expired).toBe(false);
  });

  it("kedaluwarsa setelah tanggal berlakunya lewat menurut WIB", () => {
    // 31 Mar 2027 pukul 17.30 UTC = 1 Apr 2027 pukul 00.30 WIB
    const [row] = toVoucherRows([voucher({})], new Date("2027-03-31T17:30:00Z"));
    expect(row.expired).toBe(true);
  });
});
