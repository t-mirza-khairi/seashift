import { describe, expect, it } from "vitest";
import { copyText } from "./clipboard";

describe("copyText", () => {
  it("menyalin teks lewat Clipboard API dan mengembalikan true", async () => {
    let copied = "";
    const ok = await copyText("Halo Rina", { writeText: async (t: string) => void (copied = t) });
    expect(ok).toBe(true);
    expect(copied).toBe("Halo Rina");
  });

  it("mengembalikan false saat browser menolak izin", async () => {
    const ok = await copyText("x", { writeText: async () => { throw new Error("NotAllowedError"); } });
    expect(ok).toBe(false);
  });

  it("mengembalikan false saat Clipboard API tidak tersedia", async () => {
    expect(await copyText("x", undefined)).toBe(false);
  });
});
