<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import type { SeaArea } from "../../lib/api/master";

  let {
    open,
    editing = false,
    live = false,
    saving = false,
    formError = "",
    name = $bindable(""),
    areaQuery = $bindable(""),
    seaAreaCode = $bindable(""),
    seaAreas = [],
    filteredAreas = [],
    onClose,
    onSubmit,
  }: {
    open: boolean;
    editing?: boolean;
    live?: boolean;
    saving?: boolean;
    formError?: string;
    name: string;
    areaQuery: string;
    seaAreaCode: string;
    seaAreas: SeaArea[];
    filteredAreas: SeaArea[];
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
  aria-labelledby="destination-form-dialog-title"
  closedby="any"
  onclose={onClose}
  class="destination-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div>
        <p class="eyebrow">{editing ? "Ubah destinasi" : "Destinasi baru"}</p>
        <h2 id="destination-form-dialog-title">
          {editing ? "Ubah Data Destinasi" : "Tambah Destinasi Baru"}
        </h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup form destinasi"
        onclick={() => dialog?.close()}
      >
        <Icon name="close" size={18} />
      </button>
    </header>

    <form id="mobile-destination-form" onsubmit={onSubmit} class="dialog-body" novalidate>
      <p class="hint">
        Hubungkan setiap Destinasi ke Perairan BMKG agar tinggi gelombang dan peringatan terpantau otomatis.
      </p>

      {#if !live}
        <p class="sim-banner">
          Mode simulasi aktif. Masuk ke akun Operator untuk menyimpan data Destinasi ke server.
        </p>
      {/if}

      <div class="field">
        <label for="mobile-dest-name">Nama Destinasi</label>
        <input
          id="mobile-dest-name"
          type="text"
          bind:value={name}
          placeholder="Contoh: Pulau Rubiah"
          disabled={!live || saving}
        />
      </div>

      <div class="field">
        <label for="mobile-dest-sea-area">Perairan BMKG ({seaAreas.length} pilihan)</label>
        {#if seaAreas.length > 8}
          <input
            type="search"
            bind:value={areaQuery}
            placeholder="Cari nama perairan BMKG…"
            disabled={!live || saving}
            aria-label="Cari perairan BMKG"
            class="area-search"
          />
        {/if}
        <select
          id="mobile-dest-sea-area"
          bind:value={seaAreaCode}
          disabled={!live || saving || filteredAreas.length === 0}
        >
          {#each filteredAreas as area (area.code)}
            <option value={area.code}>{area.name}</option>
          {/each}
        </select>
        <p class="helper">
          Daftar perairan diambil langsung dari data pemantauan BMKG.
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
        form="mobile-destination-form"
        loading={saving}
        disabled={!live || !seaAreaCode}
        class="flex-1"
      >
        {editing ? "Simpan Perubahan" : "Tambah Destinasi"}
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .destination-dialog {
    margin: auto;
    width: min(460px, calc(100vw - 24px));
    max-height: min(88dvh, 660px);
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 24px 64px #123b4a42;
    overflow: hidden;
  }

  .destination-dialog::backdrop {
    background: #123b4a7a;
    backdrop-filter: blur(2px);
  }

  .dialog-shell {
    display: flex;
    flex-direction: column;
    max-height: min(88dvh, 660px);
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

  .field select,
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

  .field input.area-search {
    min-height: 38px;
    background: #f6f9f8;
    font-size: 13px;
    padding: 8px 12px;
  }

  .field select:focus,
  .field input:focus {
    border-color: var(--ss-ocean, #176b73);
    outline: none;
    box-shadow: 0 0 0 4px #48a9a633;
  }

  .field select:disabled,
  .field input:disabled {
    background: var(--ss-warm, #faf9f4);
    opacity: 0.75;
  }

  .helper {
    font-size: 11.5px;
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

  :global(body:has(dialog.destination-dialog[open])) {
    overflow: hidden;
  }
</style>
