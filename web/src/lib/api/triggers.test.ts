import { describe, expect, it } from "vitest";
import { ApiError } from "./client";
import { runOnce, stormErrorMessage } from "./triggers";

describe("stormErrorMessage", () => {
  const msg = (status: number, code: string) => stormErrorMessage(new ApiError(status, code, "pesan server"));

  it("tidak ada Trip Terdampak baru", () => {
    expect(msg(409, "no_affected_trips")).toBe("Tidak ada Trip Terdampak baru menurut data simulasi ini.");
  });

  it("batas satu kali per menit", () => {
    expect(msg(429, "rate_limited")).toBe("Simulasi Badai hanya bisa dijalankan 1 kali per menit. Tunggu sebentar.");
  });

  it("batas 20 Kasus per hari", () => {
    expect(msg(429, "daily_case_limit")).toBe("Batas 20 Kasus per hari sudah tercapai.");
  });

  it("input tidak valid", () => {
    expect(msg(422, "invalid_input")).toBe("Perairan atau kategori tidak valid.");
  });

  it("kode lain memakai pesan dari klien API", () => {
    expect(msg(500, "internal_error")).toBe("pesan server");
  });
});

describe("runOnce", () => {
  it("klik ganda saat request berjalan hanya menjalankan fungsi sekali", async () => {
    let calls = 0;
    let finish!: (v: string) => void;
    const run = runOnce(() => { calls++; return new Promise<string>(r => (finish = r)); });

    const first = run();
    const second = run();
    finish("ok");

    expect(await first).toBe("ok");
    expect(await second).toBe("ok");
    expect(calls).toBe(1);
  });

  it("boleh dijalankan lagi setelah request sebelumnya selesai atau gagal", async () => {
    let calls = 0;
    const run = runOnce(async () => { calls++; if (calls === 1) throw new Error("gagal"); return calls; });

    await expect(run()).rejects.toThrow("gagal");
    expect(await run()).toBe(2);
  });
});
