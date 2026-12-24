import { describe, expect, it } from "vitest";
import { formatRupiah, formatWib } from "./format";

describe("formatWib", () => {
  const now = new Date("2026-12-24T05:00:00Z"); // 12.00 WIB

  it("hari yang sama hanya menampilkan jam WIB", () => {
    expect(formatWib("2026-12-24T01:00:00Z", now)).toBe("08.00 WIB");
  });

  it("hari lain menyertakan tanggal", () => {
    expect(formatWib("2026-12-23T01:00:00Z", now)).toBe("23 Des, 08.00 WIB");
  });

  it("memakai tanggal WIB, bukan UTC", () => {
    // 18.30 UTC tanggal 23 = 01.30 WIB tanggal 24, jadi dianggap hari ini.
    expect(formatWib("2026-12-23T18:30:00Z", now)).toBe("01.30 WIB");
  });
});

describe("formatRupiah", () => {
  it("memakai pemisah ribuan titik tanpa desimal", () => {
    expect(formatRupiah(1250000)).toBe("Rp1.250.000");
  });
});
