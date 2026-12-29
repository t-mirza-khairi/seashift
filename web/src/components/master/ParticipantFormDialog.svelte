<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";

  let {
    open,
    editing = false,
    live = false,
    saving = false,
    disabled = false,
    tripSummary = "",
    formError = "",
    name = $bindable(""),
    whatsapp = $bindable("62"),
    amountPaid = $bindable(0),
    returnDate = $bindable(""),
    onClose,
    onSubmit,
  }: {
    open: boolean;
    editing?: boolean;
    live?: boolean;
    saving?: boolean;
    disabled?: boolean;
    tripSummary?: string;
    formError?: string;
    name: string;
    whatsapp: string;
    amountPaid: number;
    returnDate: string;
    onClose: () => void;
    onSubmit: (event: SubmitEvent) => void;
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
  aria-labelledby="participant-form-dialog-title"
  closedby="any"
  onclose={onClose}
  class="participant-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div>
        <p class="eyebrow">{editing ? "Ubah peserta" : "Peserta baru"}</p>
        <h2 id="participant-form-dialog-title">
          {editing ? "Ubah Data Peserta" : "Tambah Peserta Baru"}
        </h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup form peserta"
        onclick={() => dialog?.close()}
      >
        <Icon name="close" size={18} />
      </button>
    </header>

    <form id="mobile-participant-form" onsubmit={onSubmit} class="dialog-body" novalidate>
      <p class="hint">
        Nomor WhatsApp diawali 62 tanpa tanda tambah atau spasi (contoh: 6281234567890).
      </p>

      {#if tripSummary}
        <p class="trip-chip">{tripSummary}</p>
      {/if}

      {#if !live}
        <p class="sim-banner">
          Mode simulasi aktif. Masuk ke akun Operator untuk menyimpan data Peserta ke server.
        </p>
      {:else if disabled}
        <p class="sim-banner">
          Pilih Trip terlebih dahulu sebelum menambahkan Peserta.
        </p>
      {/if}

      <div class="field">
        <label for="mobile-participant-name">Nama Peserta</label>
        <input
          id="mobile-participant-name"
          type="text"
          bind:value={name}
          placeholder="Contoh: Rina Putri"
          disabled={!live || disabled || saving}
        />
      </div>

      <div class="field">
        <label for="mobile-participant-wa">Nomor WhatsApp</label>
        <input
          id="mobile-participant-wa"
          type="text"
          inputmode="numeric"
          bind:value={whatsapp}
          placeholder="6281234567890"
          disabled={!live || disabled || saving}
        />
      </div>

      <div class="field">
        <label for="mobile-participant-paid">Nominal Dibayar (Rp)</label>
        <input
          id="mobile-participant-paid"
          type="number"
          min="0"
          step="1000"
          bind:value={amountPaid}
          disabled={!live || disabled || saving}
        />
      </div>

      <div class="field">
        <label for="mobile-participant-return">Tanggal Pulang Peserta (opsional)</label>
        <input
          id="mobile-participant-return"
          type="date"
          bind:value={returnDate}
          disabled={!live || disabled || saving}
        />
        <p class="field-hint">
          Membantu agen mengetahui apakah Peserta masih bisa ikut jadwal pengganti.
        </p>
      </div>

      {#if formError}
        <p role="alert" class="error-box">{formError}</p>
      {/if}
    </form>

    <footer class="dialog-footer">
      <Button variant="secondary" onclick={() => dialog?.close()} disabled={saving} class="flex-1">
        Batal
      </Button>
      <Button
        type="submit"
        form="mobile-participant-form"
        loading={saving}
        disabled={!live || disabled}
        class="flex-1"
      >
        {editing ? "Simpan Perubahan" : "Tambah Peserta"}
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .participant-dialog {
    margin: auto;
    width: min(460px, calc(100vw - 24px));
    max-height: min(88dvh, 680px);
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 24px 64px #123b4a42;
    overflow: hidden;
  }

  .participant-dialog::backdrop {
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
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .hint {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--ss-muted, #526977);
  }

  .trip-chip {
    border: 1px solid #d5e9e3;
    background: #f2faf8;
    border-radius: 11px;
    padding: 9px 12px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ss-coastal, #123b4a);
  }

  .sim-banner {
    border: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-warm, #faf9f4);
    border-radius: 11px;
    padding: 10px 12px;
    font-size: 12px;
    color: var(--ss-muted, #526977);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ss-coastal, #123b4a);
  }

  .field input {
    width: 100%;
    min-height: 44px;
    border-radius: 11px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: #ffffff;
    padding: 10px 12px;
    font-size: 14px;
    color: var(--ss-coastal, #123b4a);
  }

  .field input:focus {
    border-color: var(--ss-ocean, #176b73);
    outline: none;
    box-shadow: 0 0 0 4px #48a9a633;
  }

  .field input:disabled {
    background: var(--ss-warm, #faf9f4);
    opacity: 0.75;
  }

  .field-hint {
    font-size: 11.5px;
    line-height: 1.4;
    color: var(--ss-muted, #526977);
  }

  .error-box {
    border-radius: 11px;
    border: 1px solid #fecaca;
    background: #fef2f2;
    padding: 10px 12px;
    font-size: 12px;
    font-weight: 500;
    color: #b91c1c;
  }

  .dialog-footer {
    display: flex;
    gap: 10px;
    padding: 14px 18px calc(14px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-surface, #ffffff);
  }

  :global(body:has(dialog.participant-dialog[open])) {
    overflow: hidden;
  }
</style>
