import { describe, expect, it } from "vitest";
import { ApiError } from "./api/client";
import {
  describeMoneyDifference,
  formatDecisionDuration,
  isOutcomeVisible,
  outcomeErrorMessage,
} from "./caseOutcome";

describe("isOutcomeVisible", () => {
  it("hanya tampil saat Menunggu Jawaban atau Selesai", () => {
    expect(isOutcomeVisible("awaiting_responses")).toBe(true);
    expect(isOutcomeVisible("done")).toBe(true);
    for (const status of ["draft", "submitted", "approved", "rejected", "needs_manual_handling"] as const) {
      expect(isOutcomeVisible(status)).toBe(false);
    }
  });
});

describe("formatDecisionDuration", () => {
  const opened = "2026-12-21T08:00:00+07:00";

  it("menulis menit saja bila kurang dari satu jam", () => {
    expect(formatDecisionDuration(opened, "2026-12-21T08:45:00+07:00")).toBe("45 menit");
  });

  it("menulis jam dan menit", () => {
    expect(formatDecisionDuration(opened, "2026-12-21T10:15:00+07:00")).toBe("2 jam 15 menit");
    expect(formatDecisionDuration(opened, "2026-12-21T11:00:00+07:00")).toBe("3 jam");
  });

  it("menulis hari dan jam untuk proses yang lebih lama", () => {
    expect(formatDecisionDuration(opened, "2026-12-22T12:30:00+07:00")).toBe("1 hari 4 jam");
    expect(formatDecisionDuration(opened, "2026-12-23T08:00:00+07:00")).toBe("2 hari");
  });

  it("menulis kurang dari 1 menit untuk selisih sangat singkat", () => {
    expect(formatDecisionDuration(opened, "2026-12-21T08:00:30+07:00")).toBe("kurang dari 1 menit");
  });

  it("menulis tanda pisah bila waktu tidak valid atau terbalik", () => {
    expect(formatDecisionDuration(opened, "bukan-tanggal")).toBe("—");
    expect(formatDecisionDuration(opened, "2026-12-21T07:00:00+07:00")).toBe("—");
  });
});

describe("describeMoneyDifference", () => {
  it("menyebut selisih di atas perkiraan", () => {
    expect(describeMoneyDifference(1_500_000, 1_250_000)).toEqual({
      direction: "above",
      text: "Rp250.000 di atas perkiraan campuran",
    });
  });

  it("menyebut selisih di bawah perkiraan", () => {
    expect(describeMoneyDifference(900_000, 1_250_000)).toEqual({
      direction: "below",
      text: "Rp350.000 di bawah perkiraan campuran",
    });
  });

  it("menyebut sama bila tidak ada selisih", () => {
    expect(describeMoneyDifference(750_000, 750_000)).toEqual({
      direction: "equal",
      text: "Sama dengan perkiraan campuran",
    });
  });

  it("tidak pernah mengklaim penghematan", () => {
    for (const [actual, simulated] of [[1, 2], [2, 1], [3, 3]]) {
      expect(describeMoneyDifference(actual, simulated).text.toLowerCase()).not.toMatch(/hemat|untung|rugi/);
    }
  });
});

describe("outcomeErrorMessage", () => {
  it("404 not_found: Kasus tidak ditemukan", () => {
    expect(outcomeErrorMessage(new ApiError(404, "not_found", "not found"))).toBe(
      "Hasil Kasus tidak ditemukan untuk Operator ini.",
    );
  });

  it("409 not_approved: hasil baru ada setelah disetujui", () => {
    expect(outcomeErrorMessage(new ApiError(409, "not_approved", "not approved"))).toBe(
      "Hasil tersedia setelah Kasus disetujui Owner.",
    );
  });

  it("endpoint belum ada di server", () => {
    expect(outcomeErrorMessage(new ApiError(404, "request_failed", "Not Found"))).toBe(
      "Hasil Kasus belum tersedia di server. Tunggu pembaruan backend.",
    );
    expect(outcomeErrorMessage(new ApiError(501, "request_failed", "Not Implemented"))).toBe(
      "Hasil Kasus belum tersedia di server. Tunggu pembaruan backend.",
    );
  });

  it("kesalahan lain memakai pesan server atau pesan umum", () => {
    expect(outcomeErrorMessage(new ApiError(500, "internal", "Server sibuk"))).toBe("Server sibuk");
    expect(outcomeErrorMessage(new Error("x"))).toBe("Hasil Kasus gagal dimuat.");
  });
});
