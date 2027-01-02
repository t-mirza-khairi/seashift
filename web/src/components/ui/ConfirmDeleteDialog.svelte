<script lang="ts">
  import Button from "./Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";

  let {
    open,
    eyebrow = "Konfirmasi hapus",
    title = "Hapus Data?",
    itemLabel = "Item",
    itemName = "",
    itemDetail = "",
    description = "Tindakan ini tidak dapat dibatalkan. Data yang dihapus tidak bisa dikembalikan.",
    confirmLabel = "Ya, Hapus",
    loading = false,
    blocked = false,
    onClose,
    onConfirm,
  }: {
    open: boolean;
    eyebrow?: string;
    title?: string;
    itemLabel?: string;
    itemName?: string;
    itemDetail?: string;
    description?: string;
    confirmLabel?: string;
    loading?: boolean;
    /** Penghapusan pasti ditolak; alasannya ada di description. */
    blocked?: boolean;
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
  aria-labelledby="confirm-delete-dialog-title"
  aria-describedby="confirm-delete-dialog-desc"
  closedby={loading ? "none" : "any"}
  onclose={handleDialogClose}
  class="confirm-delete-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div class="header-main">
        <span class="danger-icon" aria-hidden="true">
          <Icon name="alert" size={20} />
        </span>
        <div>
          <p class="eyebrow">{eyebrow}</p>
          <h2 id="confirm-delete-dialog-title">{title}</h2>
        </div>
      </div>

      <button
        type="button"
        class="close-btn"
        aria-label="Tutup konfirmasi"
        disabled={loading}
        onclick={() => dialog?.close()}
      >
        <Icon name="close" size={18} />
      </button>
    </header>

    <div class="dialog-body">
      {#if itemName}
        <div class="target-card">
          <p class="target-label">{itemLabel}</p>
          <p class="target-name">{itemName}</p>
          {#if itemDetail}
            <p class="target-detail">{itemDetail}</p>
          {/if}
        </div>
      {/if}

      <p id="confirm-delete-dialog-desc" class="desc">{description}</p>
    </div>

    <footer class="dialog-footer">
      <Button
        variant="secondary"
        onclick={() => dialog?.close()}
        disabled={loading}
        class="flex-1"
      >
        Batal
      </Button>
      <Button
        variant="danger"
        {loading}
        disabled={blocked}
        onclick={onConfirm}
        class="flex-1"
      >
        {confirmLabel}
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .confirm-delete-dialog {
    margin: auto;
    width: min(420px, calc(100vw - 24px));
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 24px 64px #123b4a42;
    overflow: hidden;
  }

  .confirm-delete-dialog::backdrop {
    background: #123b4a7a;
    backdrop-filter: blur(2px);
  }

  .dialog-shell {
    display: flex;
    flex-direction: column;
  }

  .dialog-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 18px 18px 14px;
    border-bottom: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-surface, #ffffff);
  }

  .header-main {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .danger-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 42px;
    height: 42px;
    border-radius: 14px;
    background: #ffeded;
    color: #a63737;
    flex: none;
  }

  .eyebrow {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: #a63737;
  }

  h2 {
    margin-top: 2px;
    font-size: 18px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--ss-coastal, #123b4a);
  }

  .close-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    color: var(--ss-muted, #526977);
    background: #f2f6f7;
    cursor: pointer;
    flex: none;
  }

  .close-btn:active {
    background: var(--ss-mint, #d5e9e3);
  }

  .close-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .dialog-body {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .target-card {
    border-radius: 14px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-warm, #faf9f4);
    padding: 12px 14px;
  }

  .target-label {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--ss-muted, #526977);
  }

  .target-name {
    margin-top: 2px;
    font-size: 15px;
    font-weight: 700;
    color: var(--ss-coastal, #123b4a);
    word-break: break-word;
  }

  .target-detail {
    margin-top: 2px;
    font-size: 12.5px;
    color: var(--ss-muted, #526977);
  }

  .desc {
    font-size: 13px;
    line-height: 1.5;
    color: var(--ss-muted, #526977);
  }

  .dialog-footer {
    display: flex;
    gap: 10px;
    padding: 14px 18px calc(14px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-surface, #ffffff);
  }

  :global(body:has(dialog.confirm-delete-dialog[open])) {
    overflow: hidden;
  }
</style>
