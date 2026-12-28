import { describe, expect, it } from "vitest";
import type { LatestWeatherResponse } from "../api/weather";
import {
  buildPageNumbers,
  buildTripWeatherSlides,
  dedupeWarningsByArea,
  filterWeatherWarnings,
  toWeatherCardData,
  warningLabel,
  warningTone,
} from "./weather";

describe("warningLabel", () => {
  it("memakai label yang sama dengan kartu cuaca", () => {
    expect(warningLabel("sedang")).toBe("Gelombang sedang");
    expect(warningLabel("sangat_tinggi")).toBe("Gelombang sangat tinggi");
    expect(warningLabel("lainnya")).toBe("Peringatan gelombang");
  });
});

describe("warningTone", () => {
  it("memetakan kategori sedang ke warning dan tinggi/ekstrem ke danger", () => {
    expect(warningTone("sedang")).toBe("warning");
    expect(warningTone("tinggi")).toBe("danger");
    expect(warningTone("sangat_tinggi")).toBe("danger");
    expect(warningTone("ekstrem")).toBe("danger");
    expect(warningTone("lainnya")).toBe("warning");
  });
});

describe("dedupeWarningsByArea & filterWeatherWarnings", () => {
  const sample = [
    { sea_area_name: "Laut Arafuru bagian barat", category: "sedang", wave_max_m: 2.5 },
    { sea_area_name: "Perairan Aceh Besar - Meulaboh", category: "sedang", wave_max_m: 2.5 },
    { sea_area_name: "Perairan Sabang Banda Aceh", category: "sedang", wave_max_m: 2.5 },
    { sea_area_name: "Perairan Sabang Banda Aceh", category: "tinggi", wave_max_m: 4.0 },
    { sea_area_name: "Laut Jawa bagian tengah", category: "sedang", wave_max_m: 2.5 },
  ];

  it("menggabungkan duplikat dan memprioritaskan perairan aktif", () => {
    const result = dedupeWarningsByArea(sample, "Perairan Sabang - Banda Aceh");
    expect(result).toHaveLength(4);
    expect(result[0].sea_area_name).toBe("Perairan Sabang Banda Aceh");
    expect(result[0].wave_max_m).toBe(4.0);
  });

  it("ketik S memunculkan Sabang dan ketik A memunculkan Aceh/Arafuru", () => {
    const unique = dedupeWarningsByArea(sample);
    const matchS = filterWeatherWarnings(unique, "S");
    expect(matchS.map((w) => w.sea_area_name)).toEqual(["Perairan Sabang Banda Aceh"]);

    const matchA = filterWeatherWarnings(unique, "A");
    expect(matchA.map((w) => w.sea_area_name)).toEqual([
      "Laut Arafuru bagian barat",
      "Perairan Aceh Besar - Meulaboh",
      "Perairan Sabang Banda Aceh",
    ]);
  });

  it("query multi-karakter mendukung pencarian substring", () => {
    const unique = dedupeWarningsByArea(sample);
    const match = filterWeatherWarnings(unique, "meulaboh");
    expect(match.map((w) => w.sea_area_name)).toEqual(["Perairan Aceh Besar - Meulaboh"]);
  });
});

describe("buildPageNumbers", () => {
  it("menampilkan semua halaman jika total halaman <= 5", () => {
    expect(buildPageNumbers(1, 3)).toEqual([1, 2, 3]);
    expect(buildPageNumbers(2, 5)).toEqual([1, 2, 3, 4, 5]);
  });

  it("menyisipkan ellipsis saat total halaman lebih dari 5", () => {
    expect(buildPageNumbers(1, 8)).toEqual([1, 2, null, 8]);
    expect(buildPageNumbers(4, 8)).toEqual([1, null, 3, 4, 5, null, 8]);
    expect(buildPageNumbers(8, 8)).toEqual([1, null, 7, 8]);
  });
});

const AREA = "Perairan Sabang Banda Aceh";
const now = new Date("2026-12-24T05:00:00Z");
const fetched_at = "2026-12-24T01:00:00Z";

function snapshot(warnings: LatestWeatherResponse["warnings"]): LatestWeatherResponse {
  return { fetched_at, stale: false, warnings };
}

describe("toWeatherCardData", () => {
  it("kategori sedang menjadi label dan tinggi maksimum", () => {
    const card = toWeatherCardData(
      snapshot([{ sea_area_name: AREA, category: "sedang", wave_max_m: 2.5 }]), AREA, now);
    expect(card.statusLabel).toBe("Gelombang sedang");
    expect(card.statusTone).toBe("warning");
    expect(card.waveHeight).toBe("Maks. 2,5 m");
    expect(card.updatedAt).toBe("Data per 08.00 WIB");
    expect(card.source).toBe("BMKG");
    expect(card.windSpeed).toBeNull();
  });

  it("mengambil peringatan terberat di perairan yang sama", () => {
    const card = toWeatherCardData(snapshot([
      { sea_area_name: AREA, category: "sedang", wave_max_m: 2.5 },
      { sea_area_name: AREA, category: "tinggi", wave_max_m: 4 },
    ]), AREA, now);
    expect(card.statusLabel).toBe("Gelombang tinggi");
    expect(card.statusTone).toBe("danger");
    expect(card.waveHeight).toBe("Maks. 4 m");
  });

  it("peringatan perairan lain diabaikan untuk status kartu", () => {
    const card = toWeatherCardData(snapshot([
      { sea_area_name: "Perairan Selat Malaka", category: "ekstrem", wave_max_m: 9 },
    ]), AREA, now);
    expect(card.statusLabel).toBe("Tidak ada peringatan menurut data");
    expect(card.statusTone).toBe("normal");
    expect(card.waveHeight).toBe("—");
    expect(card.warnings).toHaveLength(1);
  });

  it("snapshot kosong tidak dianggap tanpa peringatan", () => {
    const card = toWeatherCardData({ fetched_at: null, stale: true, warnings: [] }, AREA, now);
    expect(card.statusLabel).toBe("Belum ada data BMKG");
    expect(card.updatedAt).toBe("Menunggu data pertama");
    expect(card.stale).toBe(true);
  });

  it("kategori lain dan ekstrem dipetakan dengan benar", () => {
    const label = (category: string, wave_max_m: number) =>
      toWeatherCardData(snapshot([{ sea_area_name: AREA, category, wave_max_m }]), AREA, now);
    expect(label("sangat_tinggi", 6).statusLabel).toBe("Gelombang sangat tinggi");
    expect(label("ekstrem", 9).statusLabel).toBe("Gelombang ekstrem");
    expect(label("ekstrem", 9).statusTone).toBe("danger");
    expect(label("tidak_dikenal", 3).statusLabel).toBe("Peringatan gelombang");
    expect(label("tidak_dikenal", 3).statusTone).toBe("warning");
  });

  it("tidak pernah menulis kata aman", () => {
    const cases = [
      snapshot([]),
      snapshot([{ sea_area_name: AREA, category: "sedang", wave_max_m: 2.5 }]),
      { fetched_at: null, stale: true, warnings: [] },
    ];
    for (const input of cases) {
      expect(JSON.stringify(toWeatherCardData(input, AREA, now)).toLowerCase()).not.toMatch(/\baman\b/);
    }
  });
});

describe("buildTripWeatherSlides", () => {
  it("membuat satu slide per Trip aktif dan menandai Trip yang melewati batas kapal", () => {
    const slides = buildTripWeatherSlides({
      weather: snapshot([{ sea_area_name: "Perairan Sabang - Banda Aceh", category: "sedang", wave_max_m: 2.5 }]),
      destinations: [{ id: "d1", name: "Pulau Rubiah", sea_area_code: "P.A.04" }],
      routes: [
        { id: "r1", name: "Rute Rubiah Pagi", destination_ids: ["d1"], extra_cost: 0 },
        { id: "r2", name: "Rute Rubiah Siang", destination_ids: ["d1"], extra_cost: 0 },
      ],
      vessels: [
        { id: "v1", name: "KM Kecil", vessel_type: "open_deck", capacity: 10, max_wave_m: 1.5 },
        { id: "v2", name: "KM Besar", vessel_type: "cabin", capacity: 20, max_wave_m: 3.0 },
      ],
      trips: [
        { id: "t2", route_id: "r2", vessel_id: "v2", departure_at: "2026-12-25T05:00:00Z", status: "scheduled", vendor_costs: [] },
        { id: "t1", route_id: "r1", vessel_id: "v1", departure_at: "2026-12-25T01:00:00Z", status: "scheduled", vendor_costs: [] },
      ],
      now,
    });

    expect(slides).toHaveLength(2);
    expect(slides[0].tripName).toBe("Rute Rubiah Pagi");
    expect(slides[0].affectedByWave).toBe(true);
    expect(slides[0].waveHeight).toBe("Maks. 2,5 m");
    expect(slides[1].tripName).toBe("Rute Rubiah Siang");
    expect(slides[1].affectedByWave).toBe(false);
    expect(JSON.stringify(slides).toLowerCase()).not.toMatch(/\baman\b/);
  });

  it("tanpa Trip memakai perairan Destinasi Operator atau ringkasan BMKG", () => {
    const slides = buildTripWeatherSlides({
      weather: snapshot([]),
      destinations: [],
      routes: [],
      vessels: [],
      trips: [],
      now,
    });
    expect(slides).toHaveLength(1);
    expect(slides[0].seaArea).toBe("Pemantauan Cuaca BMKG");
    expect(slides[0].statusLabel).toBe("Tidak ada peringatan menurut data");
  });
});
