<script lang="ts">
  import Card from "../ui/Card.svelte";
  import Button from "../ui/Button.svelte";
  import { ApiError } from "../../lib/api/client";
  import { createInvitation } from "../../lib/api/invitation";
  import type { UserRole } from "../../lib/api/auth";

  let {
    role,
    live = false,
  }: {
    role?: UserRole;
    live?: boolean;
  } = $props();

  let inviteUrl = $state("");
  let expiresAt = $state("");
  let loading = $state(false);
  let copied = $state(false);
  let errorMsg = $state("");

  const isOwner = $derived(role === "owner");

  async function handleInvite() {
    loading = true;
    errorMsg = "";
    copied = false;
    try {
      const res = await createInvitation();
      inviteUrl = res.url;
      expiresAt = new Date(res.expires_at).toLocaleDateString("id-ID", {
        day: "numeric",
        month: "long",
        year: "numeric",
      });
    } catch (err) {
      errorMsg = err instanceof ApiError ? err.message : "Gagal membuat undangan.";
    } finally {
      loading = false;
    }
  }

  async function copyLink() {
    if (!inviteUrl) return;
    try {
      await navigator.clipboard.writeText(inviteUrl);
      copied = true;
    } catch {
      errorMsg = "Gagal menyalin otomatis. Salin link secara manual.";
    }
  }
</script>

<Card>
  <h2 class="text-base font-bold text-[var(--ss-coastal)]">Undang Admin Ops</h2>
  <p class="mt-1 text-sm text-[var(--ss-muted)]">
    Buat link undangan sekali pakai yang berlaku 7 hari.
  </p>

  {#if !live}
    <p class="mt-4 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] px-3.5 py-2.5 text-xs text-[var(--ss-muted)]">
      Masuk sebagai Owner untuk membuat link undangan.
    </p>
  {:else if !isOwner}
    <p class="mt-4 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] px-3.5 py-2.5 text-xs text-[var(--ss-muted)]">
      Hanya Owner yang dapat membuat link undangan.
    </p>
  {:else}
    <div class="mt-4">
      <Button {loading} onclick={handleInvite}>
        {loading ? "Membuat link..." : "Buat Link Undangan"}
      </Button>
    </div>

    {#if errorMsg}
      <p role="alert" class="mt-3 text-xs font-medium text-[var(--ss-danger)]">{errorMsg}</p>
    {/if}

    {#if inviteUrl}
      <div class="mt-4 space-y-2 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-3.5">
        <div class="flex items-center gap-2">
          <input
            type="text"
            readonly
            value={inviteUrl}
            aria-label="Link undangan Admin Ops"
            class="w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-xs text-[var(--ss-coastal)]"
          />
          <Button size="sm" variant="secondary" onclick={copyLink}>
            {copied ? "Tersalin" : "Salin"}
          </Button>
        </div>
        <p class="text-[11px] text-[var(--ss-muted)]">Berlaku hingga {expiresAt}.</p>
      </div>
    {/if}
  {/if}
</Card>
