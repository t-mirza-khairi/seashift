import { describe, expect, it } from "vitest";
import { googleLoginErrorMessage } from "./googleLoginError";

describe("googleLoginErrorMessage", () => {
  it.each([
    ["account_conflict", "sudah terdaftar"],
    ["email_unverified", "belum terverifikasi"],
    ["invalid_state", "kedaluwarsa"],
    ["oauth_error", "dibatalkan atau gagal"],
  ])("menerjemahkan %s", (code, expected) => {
    expect(googleLoginErrorMessage(`?error=${code}`)).toContain(expected);
  });

  it.each(["", "?error=", "?error=constructor", "?error=%3Cb%3Ehalo%3C%2Fb%3E", "?lain=oauth_error"])(
    "mengabaikan query tak dikenal: %s",
    (search) => {
      expect(googleLoginErrorMessage(search)).toBe("");
    },
  );
});
