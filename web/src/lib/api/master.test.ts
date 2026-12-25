import { describe, expect, it } from "vitest";
import { isoToWibLocalInput, wibLocalInputToIso } from "./master";

describe("konversi waktu WIB untuk form Trip", () => {
  it("mengubah ISO UTC ke nilai datetime-local WIB", () => {
    expect(isoToWibLocalInput("2027-01-10T00:00:00Z")).toBe("2027-01-10T07:00");
    expect(isoToWibLocalInput("2027-01-10T01:30:00+00:00")).toBe("2027-01-10T08:30");
  });

  it("mengubah nilai datetime-local WIB kembali ke ISO UTC", () => {
    expect(wibLocalInputToIso("2027-01-10T07:00")).toBe("2027-01-10T00:00:00.000Z");
    expect(wibLocalInputToIso("2027-01-10T08:30")).toBe("2027-01-10T01:30:00.000Z");
  });

  it("mengembalikan string kosong untuk nilai kosong atau tidak valid", () => {
    expect(isoToWibLocalInput("bukan-tanggal")).toBe("");
    expect(wibLocalInputToIso("   ")).toBe("");
  });
});
