<script lang="ts">
  import Button from "../ui/Button.svelte";
  import DashboardIcon from "../icons/DashboardIcon.svelte";

  let {
    open = false,
    accountName = "",
    accountEmail = "",
    loading = false,
    onClose,
    onConfirm,
  }: {
    open: boolean;
    accountName?: string;
    accountEmail?: string;
    loading?: boolean;
    onClose: () => void;
    onConfirm: () => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });

  function handleDialogClose() {
    if (loading) return;
    onClose();
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="confirm-logout-dialog-title"
  aria-describedby="confirm-logout-dialog-desc"
  closedby={loading ? "none" : "any"}
  onclose={handleDialogClose}
  class="logout-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div class="title-wrap">
        <span class="title-icon" aria-hidden="true">
          <svg
            width="18"
            height="18"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
            <polyline points="16 17 21 12 16 7" />
            <line x1="21" y1="12" x2="9" y2="12" />
          </svg>
        </span>
        <h2 id="confirm-logout-dialog-title">Keluar dari akun?</h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup konfirmasi keluar"
        disabled={loading}
        onclick={() => dialog?.close()}
      >
        <DashboardIcon name="close" size={18} />
      </button>
    </header>

    <div class="dialog-body">
      {#if accountName || accountEmail}
        <div class="account-box">
          {#if accountName}
            <p class="account-name">{accountName}</p>
          {/if}
          {#if accountEmail}
            <p class="account-email">{accountEmail}</p>
          {/if}
        </div>
      {/if}

      <p id="confirm-logout-dialog-desc" class="desc">
        Sesi Anda di perangkat ini akan diakhiri. Anda perlu masuk kembali untuk mengelola Trip dan Kasus.
      </p>
    </div>

    <footer class="dialog-footer">
      <Button
        variant="secondary"
        class="cancel-btn"
        disabled={loading}
        onclick={() => dialog?.close()}
      >
        Batal
      </Button>
      <Button
        variant="danger"
        class="confirm-btn"
        {loading}
        onclick={onConfirm}
      >
        {loading ? "Keluar..." : "Ya, Keluar"}
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .logout-dialog {
    margin: auto;
    padding: 0;
    width: min(26rem, calc(100vw - 24px));
    max-width: none;
    border: 1px solid #cfe0de;
    border-radius: 20px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 18px 42px -12px #123b4a33;
    overflow: hidden;
  }

  .logout-dialog::backdrop {
    background: #123b4a73;
  }

  .dialog-shell {
    display: grid;
    grid-template-rows: auto 1fr auto;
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
    background: #fae8e8;
    color: #a83a3a;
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

  .close-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .dialog-body {
    display: grid;
    gap: 0.875rem;
    padding: 1.125rem;
  }

  .account-box {
    padding: 0.75rem 0.875rem;
    border: 1px solid #e6dfd0;
    border-radius: 13px;
    background: #f8f5ec;
  }

  .account-name {
    font-size: 0.9375rem;
    font-weight: 700;
    color: var(--ss-coastal, #123b4a);
    overflow-wrap: anywhere;
  }

  .account-email {
    margin-top: 0.125rem;
    font-size: 0.875rem;
    color: #46616e;
    overflow-wrap: anywhere;
  }

  .desc {
    font-size: 0.9375rem;
    line-height: 1.5;
    color: #435e6b;
  }

  .dialog-footer {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    padding: 0.875rem 1.125rem 1.125rem;
    border-top: 1px solid #e4eeec;
    background: #ffffff;
  }

  :global(body:has(dialog.logout-dialog[open])) {
    overflow: hidden;
  }

  @media (max-width: 760px) {
    .close-btn {
      width: 44px;
      height: 44px;
    }

    .dialog-footer {
      display: grid;
      grid-template-columns: 1fr 1fr;
    }

    .dialog-footer :global(.cancel-btn),
    .dialog-footer :global(.confirm-btn) {
      min-height: 46px;
      font-size: 0.875rem;
    }
  }
</style>
