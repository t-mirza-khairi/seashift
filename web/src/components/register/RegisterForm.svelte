<script lang="ts">
  import PhoneInput from "./PhoneInput.svelte";
  import RegisterPasswordField from "./RegisterPasswordField.svelte";
  import GoogleButton from "../login/GoogleButton.svelte";

  let fullName = $state("");
  let email = $state("");
  let phone = $state("");
  let password = $state("");
  let confirmPassword = $state("");
  let errorMessage = $state("");
  let successMessage = $state("");
  let isLoading = $state(false);

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (isLoading) return;

    errorMessage = "";
    successMessage = "";

    const trimmedFullName = fullName.trim();
    const trimmedEmail = email.trim();
    const cleanedPhone = phone.replace(/[\s\-+]/g, "");

    if (
      !trimmedFullName ||
      !trimmedEmail ||
      !phone.trim() ||
      !password.trim() ||
      !confirmPassword.trim()
    ) {
      errorMessage = "Semua kolom wajib diisi.";
      return;
    }

    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(trimmedEmail)) {
      errorMessage = "Format email tidak valid.";
      return;
    }

    if (!/^\d{10,15}$/.test(cleanedPhone)) {
      errorMessage = "No. telepon harus berisi 10–15 digit angka.";
      return;
    }

    if (password.length < 8) {
      errorMessage = "Password minimal 8 karakter.";
      return;
    }

    if (password !== confirmPassword) {
      errorMessage = "Konfirmasi password tidak cocok.";
      return;
    }

    isLoading = true;
    await new Promise((resolve) => setTimeout(resolve, 600));
    isLoading = false;

    password = "";
    confirmPassword = "";
    successMessage = `Berhasil simulasi daftar untuk ${trimmedFullName} (${trimmedEmail})`;
  }

  function handleGoogleRegister() {
    if (isLoading) return;
    errorMessage = "";
    successMessage =
      "Tombol Daftar dengan Google ditekan (belum dihubungkan ke OAuth).";
  }
</script>

<form onsubmit={handleSubmit} class="space-y-2" novalidate>
  <div>
    <label
      for="register-full-name"
      class="block text-xs font-semibold text-[#123B4A]"
    >
      Nama Lengkap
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
          <circle cx="12" cy="8" r="4" />
          <path d="M5 20a7 7 0 0 1 14 0" />
        </svg>
      </span>
      <input
        id="register-full-name"
        type="text"
        bind:value={fullName}
        placeholder="Masukkan nama lengkap Anda"
        autocomplete="name"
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
        class="w-full rounded-xl border border-[#C8DDD7] bg-white py-1.5 pl-9 pr-3 text-sm text-[#123B4A] shadow-[0_1px_2px_rgba(18,59,74,0.03)] transition duration-200 placeholder:text-[#5E7A84] hover:border-[#48A9A6] focus:border-[#176B73] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
      />
    </div>
  </div>

  <PhoneInput bind:value={phone} />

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

  <GoogleButton onclick={handleGoogleRegister} label="Daftar dengan Google" />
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
