<script lang="ts">
  import RegisterPasswordField from "../register/RegisterPasswordField.svelte";
  import Button from "../ui/Button.svelte";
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
    <p role="alert" class="rounded-lg bg-amber-50 px-3 py-2 text-xs text-amber-800">
      Link undangan tidak valid atau tidak memiliki token.
    </p>
  {/if}

  {#if errorMsg}
    <p role="alert" class="rounded-lg bg-red-50 px-3 py-2 text-xs text-red-700">{errorMsg}</p>
  {/if}

  <div>
    <label for="join-email" class="block text-xs font-semibold text-[#123B4A]">Email</label>
    <input
      id="join-email"
      type="email"
      required
      bind:value={email}
      placeholder="admin@operator.com"
      class="mt-1 w-full rounded-xl border border-[#C8DDD7] bg-white px-3 py-1.5 text-sm text-[#123B4A] shadow-[0_1px_2px_rgba(18,59,74,0.03)] transition duration-200 placeholder:text-[#5E7A84] hover:border-[#48A9A6] focus:border-[#176B73] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
    />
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

  <Button
    type="submit"
    {loading}
    disabled={!token}
    class="w-full"
  >
    {loading ? "Memproses..." : "Terima Undangan"}
  </Button>
</form>
