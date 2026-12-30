// Logika halaman Profil: nama yang ditampilkan, validasi form, dan pesan error.
import { ApiError } from "./api/client";
import type { AuthSession } from "./api/auth";
import { isEndpointMissing } from "./outbox";

const MAX_NAME = 80;
const MIN_PASSWORD = 8;

/** Nama tampilan bila diisi, selain itu email. */
export function displayName(session: AuthSession | null): string {
  if (!session) return "Belum masuk";
  return session.user.display_name?.trim() || session.user.email;
}

/** Nama boleh kosong (dihapus), tetapi tidak lebih dari 80 karakter. */
export function validateDisplayName(value: string): string | null {
  return value.trim().length > MAX_NAME ? `Nama paling panjang ${MAX_NAME} karakter.` : null;
}

export function validateOperatorName(value: string): string | null {
  const name = value.trim();
  if (!name) return "Nama Operator wajib diisi.";
  if (name.length > MAX_NAME) return `Nama Operator paling panjang ${MAX_NAME} karakter.`;
  return null;
}

export type PasswordForm = { current: string; next: string; confirm: string };
export type PasswordErrors = Partial<Record<keyof PasswordForm, string>>;

/** Diperiksa di browser sebelum dikirim; server tetap memeriksa ulang. */
export function validatePasswordForm(form: PasswordForm): PasswordErrors {
  const errors: PasswordErrors = {};
  if (!form.current) errors.current = "Isi kata sandi saat ini.";
  if (form.next.length < MIN_PASSWORD) errors.next = `Kata sandi baru minimal ${MIN_PASSWORD} karakter.`;
  else if (form.next === form.current) errors.next = "Kata sandi baru harus berbeda dari yang sekarang.";
  if (!errors.next && form.confirm !== form.next) errors.confirm = "Ulangi kata sandi baru dengan tepat.";
  return errors;
}

export type EmailForm = { email: string; password: string };
export type EmailErrors = Partial<Record<keyof EmailForm, string>>;

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

/** Email baru dibandingkan tanpa huruf besar; server menyimpan email dalam huruf kecil. */
export function validateEmailForm(form: EmailForm, currentEmail: string): EmailErrors {
  const errors: EmailErrors = {};
  const email = form.email.trim().toLowerCase();
  if (!EMAIL.test(email)) errors.email = "Masukkan alamat email yang valid.";
  else if (email === currentEmail.toLowerCase()) errors.email = "Email baru sama dengan email sekarang.";
  if (!form.password) errors.password = "Isi kata sandi untuk mengonfirmasi.";
  return errors;
}

export function profileErrorMessage(error: unknown): string {
  if (isEndpointMissing(error)) return "Fitur ini belum tersedia di server. Tunggu pembaruan backend.";
  if (!(error instanceof ApiError)) return "Perubahan gagal disimpan. Coba lagi.";
  if (error.code === "wrong_password") return "Kata sandi saat ini salah.";
  if (error.code === "email_taken") return "Email ini sudah dipakai akun lain.";
  if (error.code === "no_password") return "Akun ini masuk lewat Google dan belum punya kata sandi.";
  if (error.code === "demo_readonly") {
    return "Operator demo tidak bisa mengubah profil. Data demo diatur ulang setiap malam.";
  }
  if (error.status === 403) return "Hanya Owner yang bisa melakukan ini.";
  return error.message || "Perubahan gagal disimpan. Coba lagi.";
}
