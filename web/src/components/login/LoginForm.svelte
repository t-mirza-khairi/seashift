<script lang="ts">
  import PasswordInput from "./PasswordInput.svelte";
  import GoogleButton from "./GoogleButton.svelte";
  import { ApiError } from "../../lib/api/client";
  import type { AuthSession } from "../../lib/api/auth";
  import { authStore } from "../../lib/stores/auth.svelte";
  import starAuthGoogle from "../../lib/api/AuthGoogle";

  let {
    onSuccess,
  }: {
    onSuccess?: (session: AuthSession) => void;
  } = $props();

  const MAX_EMAIL_LENGTH = 254;
  const MAX_LOCAL_PART_LENGTH = 64;
  const MIN_PASSWORD_LENGTH = 8;
  const MAX_PASSWORD_LENGTH = 128;

  const MAX_FAILED_ATTEMPTS = 5;
  const LOCKOUT_MS = 15_000;

  const BASIC_EMAIL_REGEX = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
  const STRICT_EMAIL_REGEX = /^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$/;

  const CONTROL_CHAR_REGEX = /[\u0000-\u001F\u007F]/;
  const DANGEROUS_SCRIPT_REGEX =
    /[<>]|(?:javascript|vbscript|data)\s*:|on[a-z]+\s*=|<\s*\/?\s*script/i;

  let email = $state("");
  let password = $state("");
  let errorMessage = $state("");
  let successMessage = $state("");
  let isLoading = $state(false);
  let isGoogleLoading = $state(false);
  let failedAttempts = $state(0);
  let lockedUntil = $state(0);

  function containsDangerousScript(value: string): boolean {
    return CONTROL_CHAR_REGEX.test(value) || DANGEROUS_SCRIPT_REGEX.test(value);
  }

  function isValidEmail(value: string): boolean {
    if (value.length > MAX_EMAIL_LENGTH) return false;
    if (!BASIC_EMAIL_REGEX.test(value)) return false;
    if (!STRICT_EMAIL_REGEX.test(value)) return false;

    const [localPart, domain] = value.split("@");
    if (!localPart || !domain) return false;
    if (localPart.length > MAX_LOCAL_PART_LENGTH) return false;
    if (localPart.startsWith(".") || localPart.endsWith(".")) return false;
    if (domain.startsWith(".") || domain.endsWith(".")) return false;
    if (localPart.includes("..") || domain.includes("..")) return false;

    return true;
  }

  function recordFailedAttempt(message: string) {
    failedAttempts += 1;
    if (failedAttempts >= MAX_FAILED_ATTEMPTS) {
      lockedUntil = Date.now() + LOCKOUT_MS;
      failedAttempts = 0;
      errorMessage =
        "Terlalu banyak percobaan gagal. Silakan tunggu 15 detik sebelum mencoba lagi.";
      return;
    }
    errorMessage = message;
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();

    if (isLoading || isGoogleLoading) return;

    errorMessage = "";
    successMessage = "";

    const remainingLockMs = lockedUntil - Date.now();
    if (remainingLockMs > 0) {
      const remainingSec = Math.ceil(remainingLockMs / 1000);
      errorMessage = `Terlalu banyak percobaan. Coba lagi dalam ${remainingSec} detik.`;
      return;
    }

    const trimmedEmail = email.trim().toLowerCase();

    if (!trimmedEmail || !password.trim()) {
      recordFailedAttempt("Email dan password wajib diisi.");
      return;
    }

    if (containsDangerousScript(trimmedEmail) || containsDangerousScript(password)) {
      recordFailedAttempt("Input mengandung karakter atau pola yang tidak diizinkan.");
      return;
    }

    if (!isValidEmail(trimmedEmail)) {
      recordFailedAttempt("Format email tidak valid.");
      return;
    }

    if (password.length < MIN_PASSWORD_LENGTH) {
      recordFailedAttempt(`Password minimal ${MIN_PASSWORD_LENGTH} karakter.`);
      return;
    }

    if (password.length > MAX_PASSWORD_LENGTH) {
      recordFailedAttempt(`Password maksimal ${MAX_PASSWORD_LENGTH} karakter.`);
      return;
    }

    isLoading = true;
    try {
      const session = await authStore.signIn({
        email: trimmedEmail,
        password,
      });

      failedAttempts = 0;
      lockedUntil = 0;
      email = trimmedEmail;
      password = "";
      onSuccess?.(session);
    } catch (error) {
      if (error instanceof ApiError) {
        if (error.status === 401 || error.status === 422) {
          recordFailedAttempt(error.message);
        } else {
          errorMessage = error.message;
        }
      } else {
        errorMessage = "Terjadi kesalahan saat masuk. Silakan coba lagi.";
      }
    } finally {
      isLoading = false;
    }
  }

  function handleGoogleLogin() {
    if (isLoading || isGoogleLoading) return;
    errorMessage = "";
    successMessage = "";
    isGoogleLoading = true;
    starAuthGoogle();
  }

  function handlePageShow() {
    isLoading = false;
    isGoogleLoading = false;
  }
</script>

<svelte:window onpageshow={handlePageShow} />

<form onsubmit={handleSubmit} class="space-y-4" novalidate>
  <div>
    <label for="email" class="block text-sm font-semibold">
      Email
    </label>
    <div class="relative mt-1.5">
      <span
        class="pointer-events-none absolute inset-y-0 left-0 flex items-center pl-3.5 text-[#176B73]"
        aria-hidden="true"
      >
        <svg
          class="h-4 w-4"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <rect x="3" y="5" width="18" height="14" rx="2.5" />
          <path d="m4 7 8 6 8-6" />
        </svg>
      </span>
      <input
        id="email"
        type="email"
        bind:value={email}
        placeholder="nama@email.com"
        autocomplete="email"
        autocapitalize="none"
        spellcheck="false"
        maxlength={MAX_EMAIL_LENGTH}
        required
        aria-invalid={Boolean(errorMessage)}
        class="h-12 w-full border border-[#6F8F9B] bg-white pl-11 pr-3.5 text-base text-[#102A3A] transition-colors duration-200 placeholder:text-[#55707C] hover:border-[#176B73] focus:border-[#176B73] focus:outline-2 focus:-outline-offset-2 focus:outline-[#176B73]"
      />
    </div>
  </div>

  <PasswordInput bind:value={password} />

  {#if errorMessage}
    <p
      role="alert"
      class="feedback-pop border border-red-300 bg-red-50 px-3.5 py-2.5 text-sm font-medium text-red-700"
    >
      {errorMessage}
    </p>
  {/if}

  {#if successMessage}
    <p
      role="status"
      class="feedback-pop border border-[#48A9A6] bg-[#D5E9E3] px-3.5 py-2.5 text-sm font-medium"
    >
      {successMessage}
    </p>
  {/if}

  <button
    type="submit"
    disabled={isLoading || isGoogleLoading}
    class="flex min-h-12 w-full cursor-pointer items-center justify-center gap-2 bg-[#176B73] px-4 text-sm font-semibold text-[#FAF7F0] transition-colors duration-200 hover:bg-[#16515D] disabled:cursor-not-allowed disabled:opacity-65"
  >
    {#if isLoading}
      <svg
        class="h-4 w-4 animate-spin text-[#D5E9E3]"
        viewBox="0 0 24 24"
        fill="none"
        aria-hidden="true"
      >
        <circle
          cx="12"
          cy="12"
          r="9"
          stroke="currentColor"
          stroke-opacity="0.3"
          stroke-width="2.5"
        />
        <path
          d="M21 12a9 9 0 0 0-9-9"
          stroke="currentColor"
          stroke-width="2.5"
          stroke-linecap="round"
        />
      </svg>
      <span>Memproses...</span>
    {:else}
      <span>Masuk</span>
    {/if}
  </button>

  <div class="flex items-center gap-3 py-1">
    <div class="h-px flex-1 bg-[#C9C2B4]"></div>
    <span class="text-sm text-[#34505E]">atau</span>
    <div class="h-px flex-1 bg-[#C9C2B4]"></div>
  </div>

  <GoogleButton onclick={handleGoogleLogin} disabled={isLoading || isGoogleLoading} />
</form>

<style>
  .feedback-pop {
    animation: feedbackSlideIn 220ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }

  @keyframes feedbackSlideIn {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .feedback-pop {
      animation: none;
    }
  }
</style>
