import { apiRequest } from "./client";
import type { AuthSession } from "./auth";

export interface InvitationResponse {
  url: string;
  expires_at: string;
}

export interface JoinPayload {
  token: string;
  email: string;
  password: string;
}

export function createInvitation(): Promise<InvitationResponse> {
  return apiRequest<InvitationResponse>("/api/invitations", {
    method: "POST",
  });
}

export function joinWithInvitation(payload: JoinPayload): Promise<AuthSession> {
  return apiRequest<AuthSession>("/api/auth/join", {
    method: "POST",
    body: {
      token: payload.token.trim(),
      email: payload.email.trim().toLowerCase(),
      password: payload.password,
    },
  });
}
