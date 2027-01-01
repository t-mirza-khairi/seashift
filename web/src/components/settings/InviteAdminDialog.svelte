<script lang="ts">
  import Button from "../ui/Button.svelte";
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import { ApiError } from "../../lib/api/client";
  import { createInvitation } from "../../lib/api/invitation";
  import { copyText } from "../../lib/clipboard";

  let {
    open = false,
    operatorName = "Operator",
    disabled = false,
    onClose,
  }: {
    open: boolean;
    operatorName?: string;
    disabled?: boolean;
    onClose: () => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();
  let inviteUrl = $state("");
  let expiresAt = $state("");
  let loading = $state(false);
  let copied = $state(false);
  let errorMsg = $state("");

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      copied = false;
      errorMsg = "";
      dialog.showModal();
    }
    if (!open && dialog.open) {
      dialog.close();
    }
  });

  async function handleInvite() {
    if (disabled || loading) return;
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

  async function handleCopy() {
    if (!inviteUrl) return;
    const ok = await copyText(inviteUrl);
    if (ok) {
      copied = true;
      errorMsg = "";
    } else {
      errorMsg = "Gagal menyalin otomatis. Salin link secara manual.";
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="invite-admin-dialog-title"
  closedby="any"
  onclose={onClose}
  class="invite-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div class="title-wrap">
        <span class="title-icon" aria-hidden="true">
          <DashboardIcon name="users" size={18} />
        </span>
        <h2 id="invite-admin-dialog-title">Undang Admin Ops</h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup pop up undangan"
        onclick={() => dialog?.close()}
      >
        <DashboardIcon name="close" size={18} />
      </button>
    </header>

    <div class="dialog-body">
      <p class="desc">
        Buat link undangan sekali pakai yang berlaku 7 hari untuk menambahkan Admin Ops ke
        <strong>{operatorName}</strong>.
      </p>

      {#if disabled}
        <p role="note" class="demo-note">
          Operator demo tidak dapat membuat link undangan baru.
        </p>
      {:else}
        {#if inviteUrl}
          <div class="result-box">
            <label for="invite-url-output" class="result-label">Link undangan aktif</label>
            <div class="copy-row">
              <input
                id="invite-url-output"
                type="text"
                readonly
                value={inviteUrl}
                aria-label="Link undangan Admin Ops"
                class="url-input"
                onclick={(event) => event.currentTarget.select()}
              />
              <Button size="sm" variant="secondary" class="copy-btn" onclick={handleCopy}>
                {copied ? "Tersalin" : "Salin"}
              </Button>
            </div>
            <p class="expiry">Berlaku hingga {expiresAt}.</p>
          </div>
        {/if}

        {#if errorMsg}
          <p role="alert" class="error">{errorMsg}</p>
        {/if}
      {/if}
    </div>

    <footer class="dialog-footer">
      {#if !disabled}
        <Button {loading} class="generate-btn" onclick={handleInvite}>
          {#if loading}
            Membuat link...
          {:else if inviteUrl}
            Buat Link Baru
          {:else}
            Buat Link Undangan
          {/if}
        </Button>
      {/if}
      <Button variant="ghost" class="dismiss-btn" onclick={() => dialog?.close()}>
        Tutup
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .invite-dialog {
    margin: auto;
    padding: 0;
    width: min(29rem, calc(100vw - 24px));
    max-width: none;
    max-height: calc(100dvh - 24px);
    border: 1px solid #cfe0de;
    border-radius: 20px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 18px 42px -12px #123b4a33;
    overflow: hidden;
  }

  .invite-dialog::backdrop {
    background: #123b4a73;
  }

  .dialog-shell {
    display: grid;
    grid-template-rows: auto 1fr auto;
    max-height: calc(100dvh - 24px);
  }

  .dialog-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 1rem 1.125rem;
    border-bottom: 1px solid #e4eeec;
    background: #f5faf8;
  }

  .title-wrap {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    min-width: 0;
  }

  .title-icon {
    display: grid;
    place-items: center;
    flex: none;
    width: 2rem;
    height: 2rem;
    border-radius: 10px;
    background: #d5e9e3;
    color: var(--ss-ocean, #176b73);
  }

  h2 {
    font-size: 1.0625rem;
    font-weight: 700;
    color: var(--ss-coastal, #123b4a);
  }

  .close-btn {
    display: grid;
    place-items: center;
    flex: none;
    width: 40px;
    height: 40px;
    border: 1px solid transparent;
    border-radius: 10px;
    background: transparent;
    color: var(--ss-muted, #526977);
    cursor: pointer;
  }

  .close-btn:hover {
    background: #e3f1ed;
    color: var(--ss-coastal, #123b4a);
  }

  .dialog-body {
    display: grid;
    gap: 1rem;
    padding: 1.125rem;
    overflow-y: auto;
  }

  .desc {
    font-size: 0.9375rem;
    line-height: 1.5;
    color: #435e6b;
  }

  .desc strong {
    font-weight: 700;
    color: var(--ss-coastal, #123b4a);
  }

  .demo-note {
    padding: 0.75rem 0.875rem;
    border: 1px solid #e9d3a6;
    border-radius: 12px;
    background: #fdf6e7;
    font-size: 0.875rem;
    color: #6b4a0c;
  }

  .result-box {
    display: grid;
    gap: 0.5rem;
    padding: 0.875rem;
    border: 1px solid #d2e2df;
    border-radius: 14px;
    background: #faf9f4;
  }

  .result-label {
    font-size: 0.75rem;
    font-weight: 700;
    color: #46616e;
  }

  .copy-row {
    display: flex;
    gap: 0.5rem;
    align-items: stretch;
  }

  .url-input {
    flex: 1 1 auto;
    min-width: 0;
    min-height: 44px;
    padding: 0 0.75rem;
    border: 1px solid #c3d6d4;
    border-radius: 10px;
    background: #ffffff;
    color: var(--ss-coastal, #123b4a);
    font-size: 0.875rem;
  }

  .url-input:focus {
    border-color: var(--ss-ocean, #176b73);
    outline: none;
    box-shadow: 0 0 0 3px #48a9a633;
  }

  .expiry {
    font-size: 0.8125rem;
    color: #46616e;
  }

  .error {
    font-size: 0.875rem;
    font-weight: 500;
    color: #a83a3a;
  }

  .dialog-footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
    padding: 0.875rem 1.125rem 1.125rem;
    border-top: 1px solid #e4eeec;
    background: #ffffff;
  }

  @media (max-width: 760px) {
    .close-btn {
      width: 44px;
      height: 44px;
    }

    .copy-row {
      flex-direction: column;
    }

    .url-input {
      min-height: 48px;
      font-size: 0.9375rem;
    }

    .result-box :global(.copy-btn) {
      width: 100%;
      min-height: 44px;
      font-size: 0.875rem;
    }

    .dialog-footer {
      display: grid;
      grid-template-columns: 1fr auto;
    }

    .dialog-footer :global(.generate-btn),
    .dialog-footer :global(.dismiss-btn) {
      min-height: 46px;
      font-size: 0.875rem;
    }
  }
</style>
