import { describe, expect, it } from "vitest";
import { ApiError } from "./api/client";
import { countOutbox, filterOutbox, isEndpointMissing, safeWaUrl, toOutboxRows } from "./outbox";
import type { OutboxMessage } from "./types/followup";

const msg = (over: Partial<OutboxMessage>): OutboxMessage => ({
  id: "m1",
  participant_name: "Rina Putri",
  kind: "initial",
  body: "Halo Rina, trip Anda dipindah ke kapal lain.",
  wa_url: "https://wa.me/6281200000001?text=Halo",
  sent_at: null,
  ...over,
});

describe("toOutboxRows", () => {
  it("memetakan pesan awal yang belum terkirim", () => {
    const [row] = toOutboxRows([msg({})]);
    expect(row).toMatchObject({
      id: "m1",
      name: "Rina Putri",
      kindLabel: "Pesan awal",
      sent: false,
      sentLabel: "Belum terkirim",
      waUrl: "https://wa.me/6281200000001?text=Halo",
    });
  });

  it("memberi label pengingat dan waktu terkirim dalam WIB", () => {
    const [row] = toOutboxRows(
      [msg({ kind: "reminder", sent_at: "2026-12-26T01:00:00Z" })],
      new Date("2026-12-26T05:00:00Z"),
    );
    expect(row.kindLabel).toBe("Pengingat");
    expect(row.sent).toBe(true);
    expect(row.sentLabel).toBe("Terkirim 08.00 WIB");
  });

  it("menaruh pesan yang belum terkirim di atas, urutan asli dipertahankan", () => {
    const rows = toOutboxRows([
      msg({ id: "a", sent_at: "2026-12-26T01:00:00Z" }),
      msg({ id: "b" }),
      msg({ id: "c" }),
    ]);
    expect(rows.map(r => r.id)).toEqual(["b", "c", "a"]);
  });
});

describe("filterOutbox dan countOutbox", () => {
  const rows = toOutboxRows([msg({ id: "a" }), msg({ id: "b", sent_at: "2026-12-26T01:00:00Z" })]);

  it("menyaring per status kirim", () => {
    expect(filterOutbox(rows, "pending").map(r => r.id)).toEqual(["a"]);
    expect(filterOutbox(rows, "sent").map(r => r.id)).toEqual(["b"]);
    expect(filterOutbox(rows, "all")).toHaveLength(2);
  });

  it("menghitung jumlah per status", () => {
    expect(countOutbox(rows)).toEqual({ pending: 1, unanswered: 0, sent: 1, all: 2 });
  });
});

describe("jawaban Peserta di Outbox", () => {
  const NOW = new Date("2026-12-28T05:00:00Z");
  const SENT = "2026-12-27T07:10:00Z";
  const row = (over: Partial<OutboxMessage>) => toOutboxRows([msg(over)], NOW)[0];

  it("tanpa field pilihan (jalur cadangan dari detail Kasus): jawaban tidak ditampilkan", () => {
    expect(row({ sent_at: SENT }).answer).toBeNull();
  });

  it("terkirim dan belum memilih: Belum menjawab", () => {
    expect(row({ sent_at: SENT, choice: null, chosen_at: null, is_default: false }).answer).toEqual({
      state: "waiting",
      label: "Belum menjawab",
      detail: null,
    });
  });

  it("memilih sendiri: pilihan dan waktu menjawab dalam WIB", () => {
    expect(row({ sent_at: SENT, choice: "refund", chosen_at: "2026-12-27T08:02:00Z", is_default: false }).answer).toEqual({
      state: "chosen",
      label: "Memilih Refund",
      detail: "Menjawab 27 Des, 15.02 WIB",
    });
    expect(row({ sent_at: SENT, choice: "join", chosen_at: "2026-12-27T08:02:00Z", is_default: false }).answer?.label).toBe("Tetap ikut");
  });

  it("Pilihan Bawaan tidak ditulis sebagai pilihan Peserta", () => {
    const answer = row({ sent_at: SENT, choice: "voucher", chosen_at: "2026-12-28T04:00:00Z", is_default: true }).answer;
    expect(answer).toEqual({ state: "default", label: "Pilihan Bawaan: Voucher", detail: "Diterapkan 11.00 WIB" });
  });

  it("filter Belum menjawab hanya berisi pesan terkirim yang belum dijawab", () => {
    const rows = toOutboxRows(
      [
        msg({ id: "belum-kirim", choice: null, chosen_at: null, is_default: false }),
        msg({ id: "menunggu", sent_at: SENT, choice: null, chosen_at: null, is_default: false }),
        msg({ id: "sudah", sent_at: SENT, choice: "voucher", chosen_at: SENT, is_default: false }),
        msg({ id: "bawaan", sent_at: SENT, choice: "refund", chosen_at: SENT, is_default: true }),
      ],
      NOW,
    );
    expect(filterOutbox(rows, "unanswered").map(r => r.id)).toEqual(["menunggu"]);
    expect(countOutbox(rows).unanswered).toBe(1);
  });
});

describe("safeWaUrl", () => {
  it("hanya menerima tautan https WhatsApp", () => {
    expect(safeWaUrl("https://wa.me/62812?text=Hi")).toBe("https://wa.me/62812?text=Hi");
    expect(safeWaUrl("https://api.whatsapp.com/send?phone=62812")).toBe("https://api.whatsapp.com/send?phone=62812");
  });

  it("menolak skema atau host lain", () => {
    expect(safeWaUrl("javascript:alert(1)")).toBeNull();
    expect(safeWaUrl("http://wa.me/62812")).toBeNull();
    expect(safeWaUrl("https://wa.me.evil.test/62812")).toBeNull();
    expect(safeWaUrl("bukan url")).toBeNull();
  });
});

describe("isEndpointMissing", () => {
  it("menganggap 404, 405 dan 501 sebagai endpoint belum ada", () => {
    expect(isEndpointMissing(new ApiError(404, "not_found", "x"))).toBe(true);
    expect(isEndpointMissing(new ApiError(405, "x", "x"))).toBe(true);
    expect(isEndpointMissing(new ApiError(501, "x", "x"))).toBe(true);
  });

  it("tidak menganggap error lain sebagai endpoint belum ada", () => {
    expect(isEndpointMissing(new ApiError(401, "unauthorized", "x"))).toBe(false);
    expect(isEndpointMissing(new ApiError(500, "x", "x"))).toBe(false);
    expect(isEndpointMissing(new Error("x"))).toBe(false);
  });
});
