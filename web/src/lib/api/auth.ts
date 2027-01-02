import { ApiError, apiRequest } from "./client";

export type UserRole = "owner" | "admin_ops";

export interface AuthUser {
  id: string;
  email: string;
  role: UserRole;
  /** Field profil (#147). Opsional karena server lama belum mengirimnya. */
  display_name?: string | null;
  has_password?: boolean;
}

export interface AuthOperator {
  id: string;
  name: string;
  is_demo?: boolean;
}

export interface AuthSession {
  user: AuthUser;
  operator: AuthOperator;
}

export interface LoginPayload {
  email: string;
  password: string;
}

export async function login(payload: LoginPayload): Promise<AuthSession> {
  return apiRequest<AuthSession>("/api/auth/login", {
    method: "POST",
    body: {
      email: payload.email.trim().toLowerCase(),
      password: payload.password,
    },
  });
}

export async function getMe(signal?: AbortSignal): Promise<AuthSession | null> {
  try {
    return await apiRequest<AuthSession>("/api/me", {
      method: "GET",
      signal,
    });
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) {
      return null;
    }
    throw error;
  }
}

export async function logout(): Promise<void> {
  await apiRequest<void>("/api/auth/logout", {
    method: "POST",
  });
}

export async function demoLogin(): Promise<AuthSession> {
  return apiRequest<AuthSession>("/api/auth/demo-login", { method: "POST" });
}

/** Kembalikan data Operator demo bersama ke awal; akun dan sesi tetap ada. */
export async function demoReset(): Promise<void> {
  await apiRequest<void>("/api/auth/demo-reset", { method: "POST" });
}

export async function demoSwitch(role: UserRole): Promise<AuthSession> {
  return apiRequest<AuthSession>("/api/auth/demo-switch", {
    method: "POST",
    body: { role },
  });
}
