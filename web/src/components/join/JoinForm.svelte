<script lang="ts">
  import RegisterPasswordField from "../register/RegisterPasswordField.svelte";
  import { ApiError } from "../../lib/api/client";
  import { joinWithInvitation } from "../../lib/api/invitation";
  import { authStore } from "../../lib/stores/auth.svelte";

  let {
    token,
    onSuccess,
  }: {
    token: string;
    onSuccess?: () => void;
  } = $props();

  let email = $state("");
  let password = $state("");
  let confirmPassword = $state("");
  let loading = $state(false);
  let errorMsg = $state("");

  async function handleSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!token) {
      errorMsg = "Token undangan tidak ditemukan di URL.";
      return;
    }
    if (password.length < 8) {
      errorMsg = "Kata sandi minimal 8 karakter.";
      return;
    }
    if (password !== confirmPassword) {
      errorMsg = "Konfirmasi kata sandi tidak cocok.";
      return;
    }

    loading = true;
    errorMsg = "";
    try {
      const session = await joinWithInvitation({ token, email, password });
      authStore.session = session;
      authStore.initialized = true;
      onSuccess?.();
    } catch (err) {
      errorMsg = err instanceof ApiError ? err.message : "Gagal bergabung.";
    } finally {
      loading = false;
    }
  }
</script>

<form onsubmit={handleSubmit} class="space-y-4">
  {#if !token}
    <p role="alert" class="border border-amber-300 bg-amber-50 px-3.5 py-2.5 text-sm font-medium text-amber-800">
      Link undangan tidak valid atau tidak memiliki token.
    </p>
  {/if}

  {#if errorMsg}
    <p role="alert" class="border border-red-300 bg-red-50 px-3.5 py-2.5 text-sm font-medium text-red-700">{errorMsg}</p>
  {/if}

  <div>
    <label for="join-email" class="block text-sm font-semibold">Email</label>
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
        id="join-email"
        type="email"
        required
        bind:value={email}
        placeholder="admin@operator.com"
        class="h-12 w-full border border-[#6F8F9B] bg-white pl-11 pr-3.5 text-base text-[#102A3A] transition-colors duration-200 placeholder:text-[#55707C] hover:border-[#176B73] focus:border-[#176B73] focus:outline-2 focus:-outline-offset-2 focus:outline-[#176B73]"
      />
    </div>
  </div>

  <RegisterPasswordField
    id="join-password"
    label="Kata Sandi"
    bind:value={password}
    placeholder="Minimal 8 karakter"
  />

  <RegisterPasswordField
    id="join-confirm-password"
    label="Konfirmasi Kata Sandi"
    bind:value={confirmPassword}
    placeholder="Ulangi kata sandi"
  />

  <button
    type="submit"
    disabled={loading || !token}
    class="flex min-h-12 w-full cursor-pointer items-center justify-center bg-[#176B73] px-4 text-sm font-semibold text-[#FAF7F0] transition-colors duration-200 hover:bg-[#16515D] disabled:cursor-not-allowed disabled:opacity-65"
  >
    {loading ? "Memproses..." : "Terima Undangan"}
  </button>
</form>
