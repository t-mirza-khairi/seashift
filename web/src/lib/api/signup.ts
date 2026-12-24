import { apiRequest } from "./client";
import type { AuthSession } from "./auth";

export interface RegisterPayload {
  operatorName: string;
  email: string;
  password: string;
}

export async function register(payload: RegisterPayload): Promise<AuthSession> {
  return apiRequest<AuthSession>("/api/auth/register", {
    method: "POST",
    body: {
      operator_name: payload.operatorName.trim(),
      email: payload.email.trim().toLowerCase(),
      password: payload.password,
    },
  });
}