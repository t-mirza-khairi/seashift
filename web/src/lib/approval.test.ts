import { describe, expect, it } from "vitest";
import {
  buildApproveBody,
  canAdminSubmit,
  canOwnerAct,
  hasCompleteDraft,
  isFutureDeadline,
  MAX_APPROVAL_TEXT_CHARS,
  validateMessageTemplate,
  validateRejectNote,
} from "./approval";
import type { CaseDetail, CaseTripDetail } from "./api/cases";

function sampleTrip(optionsCount: number, tripId = "trip-1"): CaseTripDetail {
  return {
    trip_id: tripId,
    departure_at: "2026-12-30T07:00:00+07:00",
    decision: null,
    options: Array.from({ length: optionsCount }, (_, i) => ({
      id: `opt-${i + 1}`,
      kind: "cancel",
      summary: `Opsi ${i + 1}`,
      new_departure_at: null,
      new_vessel_id: null,
      new_route_id: null,
      cash_simulation: {
        all_join: { held: 0, out: 1000000, vendor_lost: 0 },
        mixed: { held: 500000, out: 500000, vendor_lost: 0 },
        all_refund: { held: 0, out: 1000000, vendor_lost: 0 },
      },
    })),
  };
}

describe("approval helpers (selaras dengan api/src/approval.rs)", () => {
  it("memvalidasi kelengkapan draf untuk semua Trip", () => {
    const empty: CaseDetail = {
      id: "case-1",
      status: "draft",
      response_deadline: null,
      trips: [],
      messages: [],
    };
    const partial: CaseDetail = {
      ...empty,
      trips: [sampleTrip(1, "t1"), sampleTrip(0, "t2")],
    };
    const complete: CaseDetail = {
      ...empty,
      trips: [sampleTrip(2, "t1"), sampleTrip(1, "t2")],
    };

    expect(hasCompleteDraft(null)).toBe(false);
    expect(hasCompleteDraft(empty)).toBe(false);
    expect(hasCompleteDraft(partial)).toBe(false);
    expect(hasCompleteDraft(complete)).toBe(true);
  });

  it("membedakan hak aksi Owner dan Admin Ops sesuai Maker-Checker", () => {
    expect(canOwnerAct("owner", "draft")).toBe(true);
    expect(canOwnerAct("owner", "submitted")).toBe(true);
    expect(canOwnerAct("owner", "awaiting_responses")).toBe(false);
    expect(canOwnerAct("admin_ops", "draft")).toBe(false);
    expect(canOwnerAct("admin_ops", "submitted")).toBe(false);

    expect(canAdminSubmit("admin_ops", "draft")).toBe(true);
    expect(canAdminSubmit("admin_ops", "submitted")).toBe(false);
    expect(canAdminSubmit("owner", "draft")).toBe(false);
  });

  it("mewajibkan Tenggat Jawaban di masa depan", () => {
    const now = new Date("2026-12-27T12:00:00Z");
    expect(isFutureDeadline("2026-12-27T12:00:00Z", now)).toBe(false);
    expect(isFutureDeadline("2026-12-27T11:59:00Z", now)).toBe(false);
    expect(isFutureDeadline("", now)).toBe(false);
    expect(isFutureDeadline("2026-12-27T12:01:00Z", now)).toBe(true);
  });

  it("memvalidasi panjang message_template (opsional, maks 1000) dan reject note (wajib 1..=1000)", () => {
    expect(validateMessageTemplate("")).toBeNull();
    expect(validateMessageTemplate("   ")).toBeNull();
    expect(validateMessageTemplate("a".repeat(MAX_APPROVAL_TEXT_CHARS))).toBeNull();
    expect(validateMessageTemplate("a".repeat(MAX_APPROVAL_TEXT_CHARS + 1))).not.toBeNull();

    expect(validateRejectNote("")).not.toBeNull();
    expect(validateRejectNote("   ")).not.toBeNull();
    expect(validateRejectNote("Cari jadwal lain")).toBeNull();
    expect(validateRejectNote("a".repeat(MAX_APPROVAL_TEXT_CHARS))).toBeNull();
    expect(validateRejectNote("a".repeat(MAX_APPROVAL_TEXT_CHARS + 1))).not.toBeNull();
  });

  it("menyusun body approve secara ketat tanpa nominal dan menghilangkan message_template kosong", () => {
    const trips = [sampleTrip(2, "trip-1")];
    const withoutTemplate = buildApproveBody(
      trips,
      { "trip-1": "opt-2" },
      "2099-01-01T00:00:00Z",
      "   ",
    );
    expect(withoutTemplate).toEqual({
      decisions: [{ trip_id: "trip-1", trip_option_id: "opt-2" }],
      response_deadline: "2099-01-01T00:00:00.000Z",
    });
    expect("message_template" in withoutTemplate).toBe(false);
    expect("refund_amount" in withoutTemplate).toBe(false);

    const withTemplate = buildApproveBody(
      trips,
      { "trip-1": "opt-1" },
      "2099-01-01T00:00:00Z",
      "  Halo {nama}, jadwal berubah.  ",
    );
    expect(withTemplate).toEqual({
      decisions: [{ trip_id: "trip-1", trip_option_id: "opt-1" }],
      response_deadline: "2099-01-01T00:00:00.000Z",
      message_template: "Halo {nama}, jadwal berubah.",
    });
  });
});
