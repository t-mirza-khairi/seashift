import { ApiError } from "../api/client";
import { fetchLatestWeather, type LatestWeatherResponse } from "../api/weather";
import { toWeatherCardData } from "../mappers/weather";
import type { WeatherCardData } from "../types/dashboard";

export const DEFAULT_SEA_AREA = "Perairan Sabang Banda Aceh";

export type WeatherResource = {
  readonly state: "loading" | "ready" | "error";
  readonly data: WeatherCardData | null;
  readonly error: string | null;
  load(): Promise<void>;
};

/**
 * Status kartu cuaca mode live. Saat gagal, data tetap null:
 * kartu menampilkan error dan tidak pernah memakai angka contoh.
 */
export function createWeatherResource(
  fetcher: (signal?: AbortSignal) => Promise<LatestWeatherResponse> = fetchLatestWeather,
  seaArea: string = DEFAULT_SEA_AREA,
): WeatherResource {
  let state = $state<WeatherResource["state"]>("loading");
  let data = $state<WeatherCardData | null>(null);
  let error = $state<string | null>(null);

  async function load() {
    state = "loading";
    error = null;
    try {
      data = toWeatherCardData(await fetcher(), seaArea);
      state = "ready";
    } catch (e) {
      data = null;
      error = e instanceof ApiError ? e.message : "Data cuaca gagal dimuat.";
      state = "error";
    }
  }

  return {
    get state() { return state; },
    get data() { return data; },
    get error() { return error; },
    load,
  };
}
