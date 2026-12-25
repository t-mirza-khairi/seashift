import { apiRequest } from "./client";

// Bentuk respons mengikuti docs/openapi.yml (/weather/latest).
export type WeatherWarning = {
  sea_area_name: string;
  category: string;
  wave_max_m: number;
};

export type LatestWeatherResponse = {
  fetched_at: string | null;
  stale: boolean;
  warnings: WeatherWarning[];
};

export function fetchLatestWeather(signal?: AbortSignal): Promise<LatestWeatherResponse> {
  return apiRequest<LatestWeatherResponse>("/api/weather/latest", { signal });
}
