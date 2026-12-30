import { describe, expect, it } from "vitest";
import { ApiError } from "./api/client";
import type { AuthSession } from "./api/auth";
import {
  displayName,
  profileErrorMessage,
  validateDisplayName,
  validateEmailForm,
  validateOperatorName,
  validatePasswordForm,
} from "./profile";

const session = (user: Partial<AuthSession["user"]> = {}): AuthSession => ({
  user: { id: "u1", email: "rina@contoh.id", role: "owner", ...user },
  operator: { id: "o1", name: "Sabang Trip" },
});

describe("displayName", () => {
  it("memakai nama tampilan bila diisi", () => {
    expect(displayName(session({ display_name: "Rina Putri" }))).toBe("Rina Putri");
  });

  it("kembali ke email bila nama kosong, spasi saja, atau belum dikirim server", () => {
    expect(displayName(session({ display_name: "  " }))).toBe("rina@contoh.id");
    expect(displayName(session({ display_name: null }))).toBe("rina@contoh.id");
    expect(displayName(session())).toBe("rina@contoh.id");
  });

  it("tanpa sesi: Belum masuk", () => {
    expect(displayName(null)).toBe("Belum masuk");
  });
});

describe("validateDisplayName", () => {
  it("nama kosong boleh, artinya nama dihapus", () => {
    expect(validateDisplayName("   ")).toBeNull();
  });

  it("nama lebih dari 80 karakter ditolak", () => {
    expect(validateDisplayName("a".repeat(80))).toBeNull();
    expect(validateDisplayName("a".repeat(81))).toBe("Nama paling panjang 80 karakter.");
  });
});

describe("validateOperatorName", () => {
  it("nama Operator wajib dan paling panjang 80 karakter", () => {
    expect(validateOperatorName("  ")).toBe("Nama Operator wajib diisi.");
    expect(validateOperatorName("a".repeat(81))).toBe("Nama Operator paling panjang 80 karakter.");
    expect(validateOperatorName("Sabang Trip")).toBeNull();
  });
});

describe("validatePasswordForm", () => {
  const ok = { current: "lama-123", next: "baru-1234", confirm: "baru-1234" };

  it("form yang benar tidak punya error", () => {
    expect(validatePasswordForm(ok)).toEqual({});
  });

  it("kata sandi lama wajib diisi", () => {
    expect(validatePasswordForm({ ...ok, current: "" })).toEqual({ current: "Isi kata sandi saat ini." });
  });

  it("kata sandi baru minimal 8 karakter", () => {
    expect(validatePasswordForm({ ...ok, next: "pendek", confirm: "pendek" })).toEqual({
      next: "Kata sandi baru minimal 8 karakter.",
    });
  });

  it("kata sandi baru harus berbeda dari yang lama", () => {
    expect(validatePasswordForm({ current: "sama-1234", next: "sama-1234", confirm: "sama-1234" })).toEqual({
      next: "Kata sandi baru harus berbeda dari yang sekarang.",
    });
  });

  it("ulangi kata sandi harus sama", () => {
    expect(validatePasswordForm({ ...ok, confirm: "baru-12345" })).toEqual({
      confirm: "Ulangi kata sandi baru dengan tepat.",
    });
  });
});

describe("profileErrorMessage", () => {
  it("memetakan kode error dari server", () => {
    expect(profileErrorMessage(new ApiError(422, "wrong_password", "x"))).toBe("Kata sandi saat ini salah.");
    expect(profileErrorMessage(new ApiError(409, "no_password", "x"))).toBe(
      "Akun ini masuk lewat Google dan belum punya kata sandi.",
    );
    expect(profileErrorMessage(new ApiError(403, "demo_readonly", "x"))).toBe(
      "Operator demo tidak bisa mengubah profil. Data demo diatur ulang setiap malam.",
    );
    expect(profileErrorMessage(new ApiError(403, "forbidden", "x"))).toBe("Hanya Owner yang bisa melakukan ini.");
  });

  it("endpoint yang belum ada di server diberi pesan menunggu pembaruan", () => {
    for (const status of [404, 405, 501]) {
      expect(profileErrorMessage(new ApiError(status, "x", "x"))).toBe(
        "Fitur ini belum tersedia di server. Tunggu pembaruan backend.",
      );
    }
  });

  it("error lain memakai pesan server atau pesan umum", () => {
    expect(profileErrorMessage(new ApiError(500, "internal", "Terjadi kesalahan di server."))).toBe(
      "Terjadi kesalahan di server.",
    );
    expect(profileErrorMessage(new Error("x"))).toBe("Perubahan gagal disimpan. Coba lagi.");
  });
});

describe("validateEmailForm", () => {
  const current = "rina@contoh.id";

  it("email baru yang benar dan kata sandi terisi tidak punya error", () => {
    expect(validateEmailForm({ email: " Rina.Baru@Contoh.id ", password: "rahasia-1" }, current)).toEqual({});
  });

  it("email wajib berformat email", () => {
    expect(validateEmailForm({ email: "rina", password: "x" }, current)).toEqual({ email: "Masukkan alamat email yang valid." });
  });

  it("email baru harus berbeda dari yang sekarang, tanpa memandang huruf besar", () => {
    expect(validateEmailForm({ email: "RINA@contoh.id", password: "x" }, current)).toEqual({
      email: "Email baru sama dengan email sekarang.",
    });
  });

  it("kata sandi wajib untuk konfirmasi", () => {
    expect(validateEmailForm({ email: "baru@contoh.id", password: "" }, current)).toEqual({
      password: "Isi kata sandi untuk mengonfirmasi.",
    });
  });
});

describe("profileErrorMessage untuk email", () => {
  it("email yang sudah dipakai akun lain", () => {
    expect(profileErrorMessage(new ApiError(409, "email_taken", "x"))).toBe("Email ini sudah dipakai akun lain.");
  });
});
