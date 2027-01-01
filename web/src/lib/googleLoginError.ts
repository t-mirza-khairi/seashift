// Kode dari redirect callback Google (/masuk?error=...). Kode lain diabaikan agar isi URL tidak pernah tampil mentah.
const MESSAGES = new Map([
  ["account_conflict", "Email ini sudah terdaftar. Masuk dengan kata sandi atau akun Google yang pertama dipakai."],
  ["email_unverified", "Email akun Google Anda belum terverifikasi. Verifikasi dulu, lalu coba lagi."],
  ["invalid_state", "Sesi login Google sudah kedaluwarsa. Silakan coba lagi."],
  ["oauth_error", "Login dengan Google dibatalkan atau gagal. Silakan coba lagi."],
]);

export function googleLoginErrorMessage(search: string): string {
  return MESSAGES.get(new URLSearchParams(search).get("error") ?? "") ?? "";
}
