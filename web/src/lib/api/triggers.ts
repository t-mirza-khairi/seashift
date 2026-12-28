import { ApiError, apiRequest } from "./client";

// Kategori dan Perairan sesuai api/src/weather.rs dan seed migrasi master_data.
export const STORM_CATEGORIES = ["sedang", "tinggi", "sangat_tinggi", "ekstrem"] as const;
export type StormCategory = (typeof STORM_CATEGORIES)[number];

export type StormSeaAreaOption = {
  code: string;
  name: string;
  tripCount?: number;
};

export const STORM_SEA_AREAS: readonly StormSeaAreaOption[] = [
  { code: "P.A.04", name: "Perairan Sabang Banda Aceh" },
];

export type StormSimulationInput = { sea_area_code: string; category: StormCategory };

/** POST /api/storm-simulations. 202 berisi case_id Kasus yang dibuka. */
export function startStormSimulation(input: StormSimulationInput): Promise<{ case_id: string }> {
  return apiRequest<{ case_id: string }>("/api/storm-simulations", { method: "POST", body: input });
}

const MESSAGES: Record<string, string> = {
  no_affected_trips: "Tidak ada Trip Terdampak baru menurut data simulasi ini.",
  rate_limited: "Simulasi Badai hanya bisa dijalankan 1 kali per menit. Tunggu sebentar.",
  daily_case_limit: "Batas 20 Kasus per hari sudah tercapai.",
  invalid_input: "Perairan atau kategori tidak valid.",
};

/** Pesan Indonesia untuk kode error dari api/src/triggers.rs. */
export function stormErrorMessage(error: ApiError): string {
  return MESSAGES[error.code] ?? error.message;
}

/** Selama satu panggilan masih berjalan, panggilan berikutnya memakai promise yang sama. */
export function runOnce<T>(fn: () => Promise<T>): () => Promise<T> {
  let pending: Promise<T> | null = null;
  return () => {
    pending ??= fn().finally(() => { pending = null; });
    return pending;
  };
}
