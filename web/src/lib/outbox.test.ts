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
    expect(countOutbox(rows)).toEqual({ pending: 1, sent: 1, all: 2 });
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
