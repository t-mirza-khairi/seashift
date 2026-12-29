import { describe, expect, it } from "vitest";
import { caseCode, caseIdFromPath, caseStatusLabel, caseStatusTone, isUuid, summarizeCaseTrips, triggerKindLabel, tripOptionKindLabel } from "./caseLabels";
import type { CaseStatus } from "./types/cases";

describe("isUuid", () => {
  it("ID contoh tidak dianggap UUID backend", () => {
    expect(isUuid("KAS-042")).toBe(false);
    expect(isUuid("demo-kasus-1")).toBe(false);
    expect(isUuid("")).toBe(false);
  });

  it("UUID v4 dari backend diterima", () => {
    expect(isUuid("3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f0a3b")).toBe(true);
    expect(isUuid("3F2B9C1E-8A4D-4F6E-9B2A-1C7D5E8F0A3B")).toBe(true);
  });
});

describe("caseStatusLabel", () => {
  it("tujuh status memakai label Glossary", () => {
    const labels: Record<CaseStatus, string> = {
      draft: "Draf",
      submitted: "Diajukan",
      approved: "Disetujui",
      awaiting_responses: "Menunggu Jawaban",
      done: "Selesai",
      rejected: "Ditolak",
      needs_manual_handling: "Perlu Penanganan Manual",
    };
    for (const [status, label] of Object.entries(labels)) {
      expect(caseStatusLabel(status as CaseStatus)).toBe(label);
    }
  });

  it("Perlu Penanganan Manual bernada bahaya, Selesai bernada sukses", () => {
    expect(caseStatusTone("needs_manual_handling")).toBe("danger");
    expect(caseStatusTone("done")).toBe("success");
    expect(caseStatusTone("submitted")).toBe("warning");
  });
});

describe("tripOptionKindLabel", () => {
  it("empat jenis Opsi Trip", () => {
    expect(tripOptionKindLabel("postpone")).toBe("Tunda");
    expect(tripOptionKindLabel("swap_vessel")).toBe("Ganti Kapal");
    expect(tripOptionKindLabel("reroute")).toBe("Alih Rute");
    expect(tripOptionKindLabel("cancel")).toBe("Batal");
  });
});

describe("triggerKindLabel", () => {
  it("tiga jenis Pemicu", () => {
    expect(triggerKindLabel("bmkg_warning")).toBe("Peringatan Gelombang BMKG");
    expect(triggerKindLabel("sailing_notice")).toBe("Maklumat Pelayaran");
    expect(triggerKindLabel("storm_simulation")).toBe("Simulasi Badai");
  });
});

describe("caseIdFromPath", () => {
  it("mengambil segmen setelah /dashboard/kasus/", () => {
    expect(caseIdFromPath("/dashboard/kasus/KAS-042")).toBe("KAS-042");
    expect(caseIdFromPath("/dashboard/kasus")).toBeNull();
    expect(caseIdFromPath("/dashboard/trip/TRP-01")).toBeNull();
  });

  it("URL rusak tidak membuat halaman error", () => {
    expect(caseIdFromPath("/dashboard/kasus/%E0%A4%A")).toBe("%E0%A4%A");
  });
});

describe("caseCode", () => {
  it("mengambil 4 karakter terakhir UUID dalam huruf besar dengan awalan KAS-", () => {
    expect(caseCode("3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f61e5")).toBe("KAS-61E5");
  });

  it("tidak menggandakan awalan untuk ID contoh yang sudah berawalan KAS-", () => {
    expect(caseCode("KAS-042")).toBe("KAS-042");
    expect(caseCode("kas-042")).toBe("KAS-042");
  });

  it("mengembalikan penanda aman bila ID kosong, spasi, atau hanya awalan KAS-", () => {
    expect(caseCode("")).toBe("KAS-—");
    expect(caseCode("   ")).toBe("KAS-—");
    expect(caseCode("KAS-")).toBe("KAS-—");
  });
});

describe("summarizeCaseTrips", () => {
  it("menampilkan satu atau dua nama Trip tanpa ringkasan tambahan", () => {
    expect(summarizeCaseTrips(["Snorkeling Rubiah"], 1)).toBe("Snorkeling Rubiah");
    expect(summarizeCaseTrips(["Snorkeling Rubiah", "Diving Pulau Rondo"], 2)).toBe(
      "Snorkeling Rubiah, Diving Pulau Rondo",
    );
  });

  it("meringkas Trip ketiga dan seterusnya menjadi +N Trip", () => {
    expect(
      summarizeCaseTrips(
        ["Snorkeling Rubiah", "Diving Pulau Rondo", "Sabang Explorer", "Jelajah Iboih"],
        4,
      ),
    ).toBe("Snorkeling Rubiah, Diving Pulau Rondo, +2 Trip");
  });

  it("tetap mempertahankan nama Rute yang berulang untuk Trip berbeda", () => {
    expect(
      summarizeCaseTrips(["Snorkeling Rubiah", "Snorkeling Rubiah", "Diving Pulau Rondo"], 3),
    ).toBe("Snorkeling Rubiah, Snorkeling Rubiah, +1 Trip");
  });

  it("menangani Kasus tanpa Trip aktif dan fallback bila daftar nama belum tersedia", () => {
    expect(summarizeCaseTrips([], 0)).toBe("Belum ada Trip aktif");
    expect(summarizeCaseTrips(undefined, 2)).toBe("2 Trip");
    expect(summarizeCaseTrips(["  ", ""], 1)).toBe("1 Trip");
  });
});
