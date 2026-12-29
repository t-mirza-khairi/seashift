import { describe, expect, it } from "vitest";
import {
  approveBlockReason,
  buildApproveBody,
  canAdminSubmit,
  canOwnerAct,
  countPendingApprovals,
  defaultResponseDeadline,
  earliestEffectiveDeparture,
  effectiveDepartureForOption,
  hasCompleteDraft,
  initialSelectedDecisions,
  isFutureDeadline,
  MAX_APPROVAL_TEXT_CHARS,
  nextCaseStep,
  summarizeApprovalCashOut,
  validateMessageTemplate,
  validateRejectNote,
  validateResponseDeadline,
} from "./approval";
import type { CaseDetail, CaseTripDetail, TripOption } from "./api/cases";

function makeOption(overrides: Partial<TripOption> & { id: string }): TripOption {
  return {
    kind: "cancel",
    summary: `Opsi ${overrides.id}`,
    new_departure_at: null,
    new_vessel_id: null,
    new_route_id: null,
    cash_simulation: {
      all_join: { held: 0, out: 1_000_000, vendor_lost: 0 },
      mixed: { held: 500_000, out: 500_000, vendor_lost: 0 },
      all_refund: { held: 0, out: 1_000_000, vendor_lost: 0 },
    },
    ...overrides,
  };
}

function sampleTrip(optionsCount: number, tripId = "trip-1"): CaseTripDetail {
  return {
    trip_id: tripId,
    departure_at: "2026-12-30T07:00:00+07:00",
    decision: null,
    options: Array.from({ length: optionsCount }, (_, i) =>
      makeOption({ id: `opt-${i + 1}`, summary: `Opsi ${i + 1}` }),
    ),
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

  it("tidak memilih opsi secara otomatis sebelum Owner memilih, tetapi mempertahankan keputusan tersimpan", () => {
    const detail: CaseDetail = {
      id: "case-1",
      status: "submitted",
      response_deadline: null,
      trips: [
        sampleTrip(2, "t1"),
        { ...sampleTrip(2, "t2"), decision: "opt-2" },
      ],
      messages: [],
    };

    expect(initialSelectedDecisions(detail)).toEqual({ t2: "opt-2" });
  });

  it("mewajibkan Tenggat Jawaban di masa depan", () => {
    const now = new Date("2026-12-27T12:00:00Z");
    expect(isFutureDeadline("2026-12-27T12:00:00Z", now)).toBe(false);
    expect(isFutureDeadline("2026-12-27T11:59:00Z", now)).toBe(false);
    expect(isFutureDeadline("", now)).toBe(false);
    expect(isFutureDeadline("2026-12-27T12:01:00Z", now)).toBe(true);
  });

  it("menghitung keberangkatan efektif per jenis opsi sesuai aturan #101", () => {
    const trip: CaseTripDetail = {
      trip_id: "t1",
      departure_at: "2026-12-30T08:00:00+07:00",
      decision: null,
      options: [
        makeOption({
          id: "opt-postpone",
          kind: "postpone",
          new_departure_at: "2026-12-31T08:00:00+07:00",
        }),
        makeOption({ id: "opt-swap", kind: "swap_vessel" }),
        makeOption({ id: "opt-reroute", kind: "reroute" }),
        makeOption({ id: "opt-cancel", kind: "cancel" }),
      ],
    };

    expect(effectiveDepartureForOption(trip, trip.options[0])).toBe("2026-12-31T08:00:00+07:00");
    expect(effectiveDepartureForOption(trip, trip.options[1])).toBe("2026-12-30T08:00:00+07:00");
    expect(effectiveDepartureForOption(trip, trip.options[2])).toBe("2026-12-30T08:00:00+07:00");
    expect(effectiveDepartureForOption(trip, trip.options[3])).toBeNull();
  });

  it("menemukan keberangkatan efektif paling dekat pada Kasus campuran dan mengabaikan batal", () => {
    const trip1: CaseTripDetail = {
      trip_id: "t1",
      departure_at: "2026-12-30T08:00:00+07:00",
      decision: null,
      options: [
        makeOption({ id: "t1-cancel", kind: "cancel" }),
        makeOption({
          id: "t1-postpone",
          kind: "postpone",
          new_departure_at: "2026-12-31T09:00:00+07:00",
        }),
      ],
    };
    const trip2: CaseTripDetail = {
      trip_id: "t2",
      departure_at: "2026-12-30T10:00:00+07:00",
      decision: null,
      options: [
        makeOption({ id: "t2-swap", kind: "swap_vessel" }),
        makeOption({ id: "t2-cancel", kind: "cancel" }),
      ],
    };

    expect(earliestEffectiveDeparture([trip1, trip2], {})).toBeNull();
    expect(
      earliestEffectiveDeparture([trip1, trip2], { t1: "t1-cancel", t2: "t2-cancel" }),
    ).toBeNull();
    expect(
      earliestEffectiveDeparture([trip1, trip2], { t1: "t1-postpone", t2: "t2-swap" }),
    ).toBe("2026-12-30T10:00:00+07:00");
    expect(
      earliestEffectiveDeparture([trip1, trip2], { t1: "t1-postpone", t2: "t2-cancel" }),
    ).toBe("2026-12-31T09:00:00+07:00");
  });

  it("memvalidasi Tenggat Jawaban agar lebih awal dari keberangkatan efektif dan menyebut WIB", () => {
    const now = new Date("2026-12-29T05:00:00Z"); // 12:00 WIB
    const limit = "2026-12-30T08:00:00+07:00";

    expect(validateResponseDeadline("", limit, now)).toBe("Tenggat Jawaban wajib diisi.");
    expect(validateResponseDeadline("2026-12-29T05:00:00Z", limit, now)).toBe(
      "Tenggat Jawaban harus di masa depan.",
    );

    const atLimit = validateResponseDeadline("2026-12-30T08:00:00+07:00", limit, now);
    expect(atLimit).not.toBeNull();
    expect(atLimit).toContain("WIB");

    const afterLimit = validateResponseDeadline("2026-12-30T12:13:00+07:00", limit, now);
    expect(afterLimit).not.toBeNull();
    expect(afterLimit).toContain("WIB");

    expect(validateResponseDeadline("2026-12-30T06:00:00+07:00", limit, now)).toBeNull();
    expect(validateResponseDeadline("2026-12-30T12:13:00+07:00", null, now)).toBeNull();
  });

  it("mengisi tenggat bawaan lebih awal dari keberangkatan efektif paling dekat", () => {
    const now = new Date("2026-12-29T05:13:00Z"); // 12:13 WIB
    const trip: CaseTripDetail = {
      trip_id: "t1",
      departure_at: "2026-12-30T08:00:00+07:00",
      decision: null,
      options: [
        makeOption({ id: "opt-swap", kind: "swap_vessel" }),
        makeOption({ id: "opt-cancel", kind: "cancel" }),
      ],
    };

    const value = defaultResponseDeadline([trip], {}, null, now);
    expect(value).not.toBe("");
    const parsedMs = Date.parse(value);
    expect(parsedMs).toBeGreaterThan(now.getTime());
    expect(parsedMs).toBeLessThan(Date.parse(trip.departure_at));

    // Bila semua opsi adalah batal, kembali memakai bawaan 24 jam
    const cancelOnly: CaseTripDetail = {
      ...trip,
      options: [makeOption({ id: "opt-cancel", kind: "cancel" })],
    };
    const cancelDefault = defaultResponseDeadline([cancelOnly], { t1: "opt-cancel" }, null, now);
    expect(Date.parse(cancelDefault)).toBeGreaterThan(Date.parse(trip.departure_at));
  });

  it("merangkum rentang kas keluar lintas skenario untuk semua Trip terpilih", () => {
    const trip1: CaseTripDetail = {
      trip_id: "t1",
      departure_at: "2026-12-30T08:00:00+07:00",
      decision: null,
      options: [
        makeOption({
          id: "o1",
          kind: "swap_vessel",
          cash_simulation: {
            all_join: { held: 10_000_000, out: 0, vendor_lost: 0 },
            mixed: { held: 7_000_000, out: 3_000_000, vendor_lost: 0 },
            all_refund: { held: 0, out: 10_000_000, vendor_lost: 500_000 },
          },
        }),
      ],
    };
    const trip2: CaseTripDetail = {
      trip_id: "t2",
      departure_at: "2026-12-30T09:00:00+07:00",
      decision: null,
      options: [
        makeOption({
          id: "o2",
          kind: "reroute",
          cash_simulation: {
            all_join: { held: 8_000_000, out: 200_000, vendor_lost: 0 },
            mixed: { held: 5_000_000, out: 3_200_000, vendor_lost: 0 },
            all_refund: { held: 0, out: 8_000_000, vendor_lost: 300_000 },
          },
        }),
      ],
    };

    expect(summarizeApprovalCashOut([trip1, trip2], { t1: "o1", t2: "o2" })).toEqual({
      minOut: 200_000,
      mixedOut: 6_200_000,
      maxOut: 18_000_000,
    });
  });

  it("menjelaskan alasan tombol Setujui nonaktif secara berurutan", () => {
    expect(
      approveBlockReason({
        draftComplete: false,
        totalTrips: 2,
        decidedCount: 0,
        deadlineError: null,
        messageError: null,
      }),
    ).toContain("Draf Opsi Trip belum lengkap");

    expect(
      approveBlockReason({
        draftComplete: true,
        totalTrips: 2,
        decidedCount: 1,
        deadlineError: null,
        messageError: null,
      }),
    ).toBe("Pilih Keputusan Trip untuk 1 Trip yang tersisa sebelum menyetujui.");

    expect(
      approveBlockReason({
        draftComplete: true,
        totalTrips: 2,
        decidedCount: 2,
        deadlineError: "Tenggat Jawaban harus di masa depan.",
        messageError: null,
      }),
    ).toBe("Tenggat Jawaban harus di masa depan.");

    expect(
      approveBlockReason({
        draftComplete: true,
        totalTrips: 2,
        decidedCount: 2,
        deadlineError: null,
        messageError: null,
      }),
    ).toBeNull();
  });

  it("menghitung badge Persetujuan Owner termasuk Kasus Draf yang opsinya lengkap", () => {
    const cases = [
      { id: "c-draft-ready", status: "draft" as const },
      { id: "c-draft-empty", status: "draft" as const },
      { id: "c-submitted", status: "submitted" as const },
      { id: "c-manual", status: "needs_manual_handling" as const },
      { id: "c-awaiting", status: "awaiting_responses" as const },
    ];
    const completeDrafts = new Set(["c-draft-ready"]);

    expect(countPendingApprovals(cases, "owner", completeDrafts)).toBe(3);
    expect(countPendingApprovals(cases, "admin_ops", completeDrafts)).toBe(2);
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

describe("langkah berikutnya di detail Kasus", () => {
  const make = (status: CaseDetail["status"], trips = [sampleTrip(2)]): CaseDetail => ({
    id: "case-1",
    status,
    response_deadline: null,
    trips,
    messages: [],
  });

  it("mengarahkan Owner untuk meninjau Kasus draf atau diajukan yang opsinya lengkap", () => {
    for (const status of ["draft", "submitted"] as const) {
      expect(nextCaseStep("owner", make(status))).toMatchObject({
        target: "persetujuan",
        label: "Tinjau & putuskan",
      });
    }
  });

  it("mengarahkan Admin Ops mengajukan draf, lalu menunggu Owner tanpa tombol", () => {
    expect(nextCaseStep("admin_ops", make("draft"))).toMatchObject({
      target: "persetujuan",
      label: "Ajukan ke Owner",
    });
    const waiting = nextCaseStep("admin_ops", make("submitted"));
    expect(waiting?.text).toContain("menunggu keputusan Owner");
    expect(waiting?.target).toBeUndefined();
  });

  it("menjelaskan yang ditunggu tanpa tombol bila opsi belum lengkap", () => {
    for (const role of ["owner", "admin_ops"] as const) {
      const partial = nextCaseStep(role, make("draft", [sampleTrip(1, "t1"), sampleTrip(0, "t2")]));
      expect(partial?.text).toContain("1 dari 2 Trip");
      expect(partial?.target).toBeUndefined();

      const empty = nextCaseStep(role, make("draft", []));
      expect(empty?.text).toContain("Trip Terdampak");
      expect(empty?.target).toBeUndefined();

      const rejected = nextCaseStep(role, make("rejected"));
      expect(rejected?.text).toContain("menyusun ulang");
      expect(rejected?.target).toBeUndefined();
    }
  });

  it("menautkan Kasus yang sudah disetujui ke Outbox", () => {
    for (const status of ["approved", "awaiting_responses", "done"] as const) {
      expect(nextCaseStep("owner", make(status))?.target).toBe("outbox");
      expect(nextCaseStep("admin_ops", make(status))?.target).toBe("outbox");
    }
  });

  it("tidak menampilkan langkah untuk Perlu Penanganan Manual", () => {
    expect(nextCaseStep("owner", make("needs_manual_handling"))).toBeNull();
  });
});
