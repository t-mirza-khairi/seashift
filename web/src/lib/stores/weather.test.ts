import { describe, expect, it } from "vitest";
import { ApiError } from "../api/client";
import type { LatestWeatherResponse } from "../api/weather";
import { createWeatherResource } from "./weather.svelte";

const AREA = "Perairan Sabang Banda Aceh";

describe("createWeatherResource", () => {
  it("dimulai dalam keadaan memuat", () => {
    const weather = createWeatherResource(() => new Promise(() => {}), AREA);
    expect(weather.state).toBe("loading");
    expect(weather.data).toBeNull();
  });

  it("respons sukses menjadi data kartu", async () => {
    const res: LatestWeatherResponse = {
      fetched_at: "2026-12-24T01:00:00Z", stale: false,
      warnings: [{ sea_area_name: AREA, category: "sedang", wave_max_m: 2.5 }],
    };
    const weather = createWeatherResource(async () => res, AREA);
    await weather.load();
    expect(weather.state).toBe("ready");
    expect(weather.data?.statusLabel).toBe("Gelombang sedang");
    expect(weather.error).toBeNull();
  });

  it("sesi berakhir menampilkan error tanpa data pengganti", async () => {
    const weather = createWeatherResource(async () => {
      throw new ApiError(401, "unauthorized", "Sesi Anda berakhir. Silakan masuk kembali.");
    }, AREA);
    await weather.load();
    expect(weather.state).toBe("error");
    expect(weather.error).toBe("Sesi Anda berakhir. Silakan masuk kembali.");
    expect(weather.data).toBeNull();
  });

  it("error tak dikenal memakai pesan umum", async () => {
    const weather = createWeatherResource(async () => { throw new TypeError("x"); }, AREA);
    await weather.load();
    expect(weather.error).toBe("Data cuaca gagal dimuat.");
  });
});
