<script lang="ts">
  import RegisterPasswordField from "./RegisterPasswordField.svelte";
  import GoogleButton from "../login/GoogleButton.svelte";
  import { ApiError } from "../../lib/api/client";
  import { authStore } from "../../lib/stores/auth.svelte";
  import starAuthGoogle from "../../lib/api/AuthGoogle";

  let {
    onSuccess,
  }: {
    onSuccess?: () => void;
  } = $props();

  const MAX_OPERATOR_NAME_LENGTH = 120;
  const MAX_EMAIL_LENGTH = 254;
  const MAX_LOCAL_PART_LENGTH = 64;
  const MIN_PASSWORD_LENGTH = 8;
  const MAX_PASSWORD_LENGTH = 128;

  const BASIC_EMAIL_REGEX = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
  const STRICT_EMAIL_REGEX = /^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$/;
  const CONTROL_CHAR_REGEX = /[\u0000-\u001F\u007F]/;
  const DANGEROUS_SCRIPT_REGEX =
    /[<>]|(?:javascript|vbscript|data)\s*:|on[a-z]+\s*=|<\s*\/?\s*script/i;

  let operatorName = $state("");
  let email = $state("");
  let password = $state("");
  let confirmPassword = $state("");
  let errorMessage = $state("");
  let successMessage = $state("");
  let isLoading = $state(false);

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

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (isLoading) return;

    errorMessage = "";
    successMessage = "";

    const trimmedOperatorName = operatorName.trim();
    const trimmedEmail = email.trim().toLowerCase();

    if (
      !trimmedOperatorName ||
      !trimmedEmail ||
      !password.trim() ||
      !confirmPassword.trim()
    ) {
      errorMessage = "Semua kolom wajib diisi.";
      return;
    }

    if (
      containsDangerousScript(trimmedOperatorName) ||
      containsDangerousScript(trimmedEmail) ||
      containsDangerousScript(password)
    ) {
      errorMessage = "Input mengandung karakter atau pola yang tidak diizinkan.";
      return;
    }

    if (trimmedOperatorName.length > MAX_OPERATOR_NAME_LENGTH) {
      errorMessage = `Nama Operator maksimal ${MAX_OPERATOR_NAME_LENGTH} karakter.`;
      return;
    }

    if (!isValidEmail(trimmedEmail)) {
      errorMessage = "Format email tidak valid.";
      return;
    }

    if (password.length < MIN_PASSWORD_LENGTH) {
      errorMessage = `Password minimal ${MIN_PASSWORD_LENGTH} karakter.`;
      return;
    }

    if (password.length > MAX_PASSWORD_LENGTH) {
      errorMessage = `Password maksimal ${MAX_PASSWORD_LENGTH} karakter.`;
      return;
    }

    if (password !== confirmPassword) {
      errorMessage = "Konfirmasi password tidak cocok.";
      return;
    }

    isLoading = true;
    try {
      await authStore.signUp({
        operatorName: trimmedOperatorName,
        email: trimmedEmail,
        password,
      });

      operatorName = trimmedOperatorName;
      email = trimmedEmail;
      password = "";
      confirmPassword = "";
      onSuccess?.();
    } catch (error) {
      if (error instanceof ApiError) {
        errorMessage = error.message;
      } else {
        errorMessage = "Terjadi kesalahan saat mendaftar. Silakan coba lagi.";
      }
    } finally {
      isLoading = false;
    }
  }

  function handleGoogleRegister() {
    if (isLoading) return;
    errorMessage = "";
    successMessage = "";
    isLoading = true;
    starAuthGoogle();
  }
</script>

<form onsubmit={handleSubmit} class="space-y-2" novalidate>
  <div>
    <label
      for="register-operator-name"
      class="block text-xs font-semibold text-[#123B4A]"
    >
      Nama Operator
    </label>
    <div class="group relative mt-1">
      <span
        class="pointer-events-none absolute inset-y-0 left-0 flex items-center pl-3 text-[#48A9A6] transition-colors group-focus-within:text-[#176B73]"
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
          <path d="M3 21h18" />
          <path d="M5 21V7l8-4v18" />
          <path d="M19 21V11l-6-4" />
          <path d="M9 9h.01" />
          <path d="M9 13h.01" />
          <path d="M9 17h.01" />
        </svg>
      </span>
      <input
        id="register-operator-name"
        type="text"
        bind:value={operatorName}
        placeholder="Contoh: Nusantara Bahari"
        autocomplete="organization"
        maxlength={MAX_OPERATOR_NAME_LENGTH}
        required
        aria-invalid={Boolean(errorMessage)}
        class="w-full rounded-xl border border-[#C8DDD7] bg-white py-1.5 pl-9 pr-3 text-sm text-[#123B4A] shadow-[0_1px_2px_rgba(18,59,74,0.03)] transition duration-200 placeholder:text-[#5E7A84] hover:border-[#48A9A6] focus:border-[#176B73] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
      />
    </div>
  </div>

  <div>
    <label
      for="register-email"
      class="block text-xs font-semibold text-[#123B4A]"
    >
      Email
    </label>
    <div class="group relative mt-1">
      <span
        class="pointer-events-none absolute inset-y-0 left-0 flex items-center pl-3 text-[#48A9A6] transition-colors group-focus-within:text-[#176B73]"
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
        id="register-email"
        type="email"
        bind:value={email}
        placeholder="nama@email.com"
        autocomplete="email"
        autocapitalize="none"
        spellcheck="false"
        maxlength={MAX_EMAIL_LENGTH}
        required
        aria-invalid={Boolean(errorMessage)}
        class="w-full rounded-xl border border-[#C8DDD7] bg-white py-1.5 pl-9 pr-3 text-sm text-[#123B4A] shadow-[0_1px_2px_rgba(18,59,74,0.03)] transition duration-200 placeholder:text-[#5E7A84] hover:border-[#48A9A6] focus:border-[#176B73] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
      />
    </div>
  </div>

  <RegisterPasswordField
    id="register-password"
    label="Password"
    placeholder="Minimal 8 karakter"
    bind:value={password}
  />

  <RegisterPasswordField
    id="confirm-password"
    label="Konfirmasi Password"
    placeholder="Ulangi password Anda"
    bind:value={confirmPassword}
  />

  {#if errorMessage}
    <p
      role="alert"
      class="feedback-pop rounded-xl border border-red-200 bg-red-50/90 px-3 py-2 text-xs font-medium text-red-700"
    >
      {errorMessage}
    </p>
  {/if}

  {#if successMessage}
    <p
      role="status"
      class="feedback-pop rounded-xl border border-[#48A9A6]/40 bg-[#D5E9E3]/75 px-3 py-2 text-xs font-medium text-[#123B4A]"
    >
      {successMessage}
    </p>
  {/if}

  <button
    type="submit"
    disabled={isLoading}
    class="mt-1 flex w-full cursor-pointer items-center justify-center gap-2 rounded-xl bg-[#176B73] px-4 py-2.5 text-sm font-semibold text-[#FAF9F4] shadow-[0_8px_20px_-6px_rgba(18,59,74,0.35)] transition duration-200 hover:bg-[#123B4A] active:scale-[0.985] disabled:cursor-not-allowed disabled:opacity-65"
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
      <span>Daftar</span>
    {/if}
  </button>

  <div class="flex items-center gap-3 py-0.5">
    <div class="h-px flex-1 bg-[#D5E9E3]"></div>
    <span class="text-xs font-medium text-[#4A6670]">atau</span>
    <div class="h-px flex-1 bg-[#D5E9E3]"></div>
  </div>

  <GoogleButton onclick={handleGoogleRegister} disabled={isLoading} label="Daftar dengan Google" />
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
