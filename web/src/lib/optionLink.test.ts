import { describe, expect, it } from "vitest";
import { ApiError } from "./api/client";
import { demoOptionLink, optionErrorMessage, toOptionLinkModel } from "./optionLink";
import type { OptionLinkView } from "./types/followup";

const NOW = new Date("2026-12-25T03:00:00Z");

const view = (patch: Partial<OptionLinkView> = {}): OptionLinkView => ({
  first_name: "Rina",
  decision: { kind: "swap_vessel", new_departure_at: null },
  allowed_choices: ["join", "voucher", "refund"],
  refund_amount: 750_000,
  voucher_amount: 825_000,
  deadline: "2026-12-26T11:00:00Z",
  current_choice: null,
  ...patch,
});

describe("toOptionLinkModel", () => {
  it("sebelum tenggat: pilihan terbuka sesuai allowed_choices dengan nominal", () => {
    const m = toOptionLinkModel(view(), NOW);
    expect(m.closed).toBe(false);
    expect(m.choices.map(c => c.value)).toEqual(["join", "voucher", "refund"]);
    expect(m.choices.find(c => c.value === "refund")?.description).toContain("Rp750.000");
    expect(m.choices.find(c => c.value === "voucher")?.description).toContain("Rp825.000");
    expect(m.deadlineLabel).toBe("26 Des, 18.00 WIB");
  });

  it("Trip batal tanpa pilihan ikut", () => {
    const m = toOptionLinkModel(view({ decision: { kind: "cancel", new_departure_at: null }, allowed_choices: ["voucher", "refund"] }), NOW);
    expect(m.headline).toBe("Trip Anda dibatalkan.");
    expect(m.choices.map(c => c.value)).toEqual(["voucher", "refund"]);
  });

  it("Tunda menampilkan jadwal baru", () => {
    const m = toOptionLinkModel(view({ decision: { kind: "postpone", new_departure_at: "2026-12-27T01:00:00Z" } }), NOW);
    expect(m.headline).toBe("Trip Anda ditunda.");
    expect(m.detail).toBe("Jadwal baru: 27 Des, 08.00 WIB");
  });

  it("setelah tenggat: tertutup, tanpa pilihan, menampilkan pilihan final", () => {
    const m = toOptionLinkModel(view({ current_choice: "refund", deadline: "2026-12-24T11:00:00Z" }), NOW);
    expect(m.closed).toBe(true);
    expect(m.choices).toEqual([]);
    expect(m.finalLabel).toBe("Pilihan final Anda: Refund");
  });

  it("setelah tenggat tanpa jawaban: Pilihan Bawaan berlaku", () => {
    const m = toOptionLinkModel(view({ deadline: "2026-12-24T11:00:00Z" }), NOW);
    expect(m.finalLabel).toContain("Pilihan Bawaan");
  });

  it("tidak pernah menulis aman", () => {
    for (const kind of ["postpone", "swap_vessel", "reroute", "cancel"] as const) {
      const m = toOptionLinkModel(view({ decision: { kind, new_departure_at: "2026-12-27T01:00:00Z" } }), NOW);
      expect(JSON.stringify(m)).not.toMatch(/\baman\b/i);
    }
  });
});

describe("optionErrorMessage", () => {
  it("memetakan 404, 410, 422", () => {
    expect(optionErrorMessage(new ApiError(404, "not_found", "x"))).toBe("Tautan tidak ditemukan atau sudah tidak berlaku.");
    expect(optionErrorMessage(new ApiError(410, "deadline_passed", "x"))).toBe("Tenggat Jawaban sudah lewat. Pilihan tidak bisa diubah lagi.");
    expect(optionErrorMessage(new ApiError(422, "invalid_choice", "x"))).toBe("Pilihan ini tidak tersedia untuk Anda.");
    expect(optionErrorMessage(new ApiError(500, "x", "Terjadi kesalahan di server."))).toBe("Terjadi kesalahan di server.");
  });
});

describe("demoOptionLink", () => {
  it("token contoh hanya berawalan demo- dan tenggatnya relatif terhadap sekarang", () => {
    expect(demoOptionLink("bukan-demo", NOW)).toBeUndefined();
    const open = demoOptionLink("demo-ganti-kapal", NOW)!;
    expect(new Date(open.deadline).getTime()).toBeGreaterThan(NOW.getTime());
    const past = demoOptionLink("demo-lewat-tenggat", NOW)!;
    expect(new Date(past.deadline).getTime()).toBeLessThan(NOW.getTime());
  });
});
