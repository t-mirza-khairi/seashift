// Endpoint halaman Profil (#147).
import { apiRequest } from "./client";
import type { UserRole } from "./auth";

export interface OperatorMember {
  id: string;
  email: string;
  display_name: string | null;
  role: UserRole;
}

/** null menghapus nama tampilan. */
export function updateDisplayName(display_name: string | null): Promise<unknown> {
  return apiRequest("/api/me", { method: "PATCH", body: { display_name } });
}

export function changePassword(current_password: string, new_password: string): Promise<unknown> {
  return apiRequest("/api/me/password", { method: "PUT", body: { current_password, new_password } });
}

/** Email disimpan dalam huruf kecil; kata sandi saat ini dipakai sebagai konfirmasi. */
export function changeEmail(new_email: string, current_password: string): Promise<unknown> {
  return apiRequest("/api/me/email", {
    method: "PUT",
    body: { new_email: new_email.trim().toLowerCase(), current_password },
  });
}

export function updateOperatorName(name: string): Promise<unknown> {
  return apiRequest("/api/operator", { method: "PATCH", body: { name } });
}

export function listOperatorMembers(signal?: AbortSignal): Promise<OperatorMember[]> {
  return apiRequest<OperatorMember[]>("/api/operator/users", { signal });
}
