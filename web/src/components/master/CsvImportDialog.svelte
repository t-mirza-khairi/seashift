<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import CsvImportCard from "./CsvImportCard.svelte";

  let {
    open,
    kind = "trips",
    live = false,
    onClose,
    onImported,
  }: {
    open: boolean;
    kind?: "trips" | "participants";
    live?: boolean;
    onClose: () => void;
    onImported?: () => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="csv-import-dialog-title"
  closedby="any"
  onclose={onClose}
  class="csv-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div>
        <p class="eyebrow">Impor massal</p>
        <h2 id="csv-import-dialog-title">
          {kind === "participants" ? "Impor CSV Peserta" : "Impor CSV Trip"}
        </h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup dialog impor CSV"
        onclick={() => dialog?.close()}
      >
        <Icon name="close" size={18} />
      </button>
    </header>

    <div class="dialog-body">
      <CsvImportCard {kind} {live} embedded {onImported} />
    </div>

    <footer class="dialog-footer">
      <Button variant="secondary" onclick={() => dialog?.close()} class="w-full">
        Tutup
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .csv-dialog {
    margin: auto;
    width: min(480px, calc(100vw - 24px));
    max-height: min(88dvh, 680px);
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 24px 64px #123b4a42;
    overflow: hidden;
  }

  .csv-dialog::backdrop {
    background: #123b4a7a;
    backdrop-filter: blur(2px);
  }

  .dialog-shell {
    display: flex;
    flex-direction: column;
    max-height: min(88dvh, 680px);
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

  .eyebrow {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ss-ocean, #176b73);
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

  .dialog-body {
    flex: 1;
    overflow-y: auto;
    padding: 16px 18px;
  }

  .dialog-footer {
    padding: 14px 18px calc(14px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-surface, #ffffff);
  }

  :global(body:has(dialog.csv-dialog[open])) {
    overflow: hidden;
  }
</style>
