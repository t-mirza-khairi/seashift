import type { LatestWeatherResponse } from "../api/weather";
import type { WeatherCardData } from "../types/dashboard";
import { formatWib } from "../format";

type Status = Pick<WeatherCardData, "statusLabel" | "statusTone">;

// Kategori sesuai api/src/weather.rs (wave_max_m).
const CATEGORY: Record<string, Status> = {
  sedang: { statusLabel: "Gelombang sedang", statusTone: "warning" },
  tinggi: { statusLabel: "Gelombang tinggi", statusTone: "danger" },
  sangat_tinggi: { statusLabel: "Gelombang sangat tinggi", statusTone: "danger" },
  ekstrem: { statusLabel: "Gelombang ekstrem", statusTone: "danger" },
};
const UNKNOWN: Status = { statusLabel: "Peringatan gelombang", statusTone: "warning" };

const meters = new Intl.NumberFormat("id-ID", { maximumFractionDigits: 2 });

/** Label Indonesia untuk kategori peringatan BMKG. */
export function warningLabel(category: string): string {
  return (CATEGORY[category] ?? UNKNOWN).statusLabel;
}

/** "Maks. 2,5 m" */
export function formatWaveMax(wave_max_m: number): string {
  return `Maks. ${meters.format(wave_max_m)} m`;
}

/** Ubah snapshot BMKG dari backend menjadi isi kartu cuaca untuk satu Perairan. */
export function toWeatherCardData(
  res: LatestWeatherResponse,
  seaArea: string,
  now: Date = new Date(),
): WeatherCardData {
  const base = {
    seaArea,
    windSpeed: null,
    source: "BMKG",
    fetched_at: res.fetched_at,
    stale: res.stale,
    warnings: res.warnings,
  };

  if (res.fetched_at === null) {
    return { ...base, stale: true, statusLabel: "Belum ada data BMKG", statusTone: "normal",
      waveHeight: "—", updatedAt: "Menunggu data pertama" };
  }

  const updatedAt = `Data per ${formatWib(res.fetched_at, now)}`;
  const worst = res.warnings
    .filter(w => w.sea_area_name === seaArea)
    .reduce<LatestWeatherResponse["warnings"][number] | null>(
      (top, w) => (top === null || w.wave_max_m > top.wave_max_m ? w : top), null);

  if (worst === null) {
    return { ...base, statusLabel: "Tidak ada peringatan menurut data", statusTone: "normal",
      waveHeight: "—", updatedAt };
  }

  return { ...base, ...(CATEGORY[worst.category] ?? UNKNOWN),
    waveHeight: formatWaveMax(worst.wave_max_m), updatedAt };
}
