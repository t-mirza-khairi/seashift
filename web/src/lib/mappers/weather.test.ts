import { describe, expect, it } from "vitest";
import type { LatestWeatherResponse } from "../api/weather";
import { toWeatherCardData, warningLabel } from "./weather";

describe("warningLabel", () => {
  it("memakai label yang sama dengan kartu cuaca", () => {
    expect(warningLabel("sedang")).toBe("Gelombang sedang");
    expect(warningLabel("sangat_tinggi")).toBe("Gelombang sangat tinggi");
    expect(warningLabel("lainnya")).toBe("Peringatan gelombang");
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
