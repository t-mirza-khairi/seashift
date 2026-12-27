<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import type { Destination } from "../../lib/api/master";

  let {
    open,
    editing = false,
    live = false,
    saving = false,
    formError = "",
    name = $bindable(""),
    extraCost = $bindable(0),
    destinations = [],
    selectedDestinationIds = [],
    onToggleDestination,
    onNavigate,
    onClose,
    onSubmit,
  }: {
    open: boolean;
    editing?: boolean;
    live?: boolean;
    saving?: boolean;
    formError?: string;
    name: string;
    extraCost: number;
    destinations: Destination[];
    selectedDestinationIds: string[];
    onToggleDestination: (id: string) => void;
    onNavigate?: (path: string) => void;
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
  aria-labelledby="route-form-dialog-title"
  closedby="any"
  onclose={onClose}
  class="route-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div>
        <p class="eyebrow">{editing ? "Ubah rute" : "Rute baru"}</p>
        <h2 id="route-form-dialog-title">
          {editing ? "Ubah Data Rute" : "Tambah Rute Baru"}
        </h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup form rute"
        onclick={() => dialog?.close()}
      >
        <Icon name="close" size={18} />
      </button>
    </header>

    <form id="mobile-route-form" onsubmit={onSubmit} class="dialog-body" novalidate>
      <p class="hint">
        Gabungkan satu atau beberapa Destinasi menjadi Rute beserta biaya tambahannya jika dijadikan Rute alternatif.
      </p>

      {#if !live}
        <p class="sim-banner">
          Mode simulasi aktif. Masuk ke akun Operator untuk menyimpan data Rute ke server.
        </p>
      {/if}

      <div class="field">
        <label for="mobile-route-name">Nama Rute</label>
        <input
          id="mobile-route-name"
          type="text"
          bind:value={name}
          placeholder="Contoh: Rute Iboih — Rubiah"
          disabled={!live || saving}
        />
      </div>

      <div class="field">
        <label for="mobile-route-extra-cost">Biaya Tambahan (Rp)</label>
        <input
          id="mobile-route-extra-cost"
          type="number"
          min="0"
          step="1000"
          bind:value={extraCost}
          disabled={!live || saving}
        />
      </div>

      <div class="field">
        <span class="field-label">Pilih Destinasi (minimal 1)</span>
        {#if !live}
          <p class="helper">Masuk untuk memilih daftar Destinasi Operator.</p>
        {:else if destinations.length === 0}
          <div class="empty-dest">
            <span>Belum ada Destinasi. Buat Destinasi terlebih dahulu.</span>
            {#if onNavigate}
              <Button
                size="sm"
                variant="secondary"
                onclick={() => {
                  dialog?.close();
                  onNavigate("/dashboard/destinasi");
                }}
              >
                Buka Destinasi
              </Button>
            {/if}
          </div>
        {:else}
          <div class="dest-list">
            {#each destinations as dest (dest.id)}
              <label class={["dest-chip", selectedDestinationIds.includes(dest.id) && "selected"]}>
                <input
                  type="checkbox"
                  checked={selectedDestinationIds.includes(dest.id)}
                  disabled={!live || saving}
                  onchange={() => onToggleDestination(dest.id)}
                />
                <span class="dest-name">{dest.name}</span>
                <span class="dest-code">({dest.sea_area_code})</span>
              </label>
            {/each}
          </div>
        {/if}
      </div>

      {#if formError}
        <p role="alert" class="error-box">{formError}</p>
      {/if}
    </form>

    <footer class="dialog-footer">
      <Button variant="secondary" onclick={() => dialog?.close()} disabled={saving} class="flex-1">
        Batal
      </Button>
      <Button type="submit" form="mobile-route-form" loading={saving} disabled={!live} class="flex-1">
        {editing ? "Simpan Perubahan" : "Tambah Rute"}
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .route-dialog {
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

  .route-dialog::backdrop {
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

  .field label,
  .field-label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ss-coastal, #123b4a);
  }

  .field input[type="text"],
  .field input[type="number"] {
    width: 100%;
    min-height: 44px;
    border-radius: 11px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: #ffffff;
    padding: 10px 12px;
    font-size: 14px;
    color: var(--ss-coastal, #123b4a);
  }

  .field input[type="text"]:focus,
  .field input[type="number"]:focus {
    border-color: var(--ss-ocean, #176b73);
    outline: none;
    box-shadow: 0 0 0 4px #48a9a633;
  }

  .field input:disabled {
    background: var(--ss-warm, #faf9f4);
    opacity: 0.75;
  }

  .helper {
    font-size: 12px;
    color: var(--ss-muted, #526977);
  }

  .empty-dest {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    border-radius: 11px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-warm, #faf9f4);
    padding: 10px 12px;
    font-size: 12px;
    color: var(--ss-muted, #526977);
  }

  .dest-list {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .dest-chip {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 40px;
    border-radius: 11px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: #ffffff;
    padding: 8px 12px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--ss-muted, #526977);
    cursor: pointer;
    transition: border-color 140ms, background-color 140ms;
  }

  .dest-chip.selected {
    border-color: var(--ss-ocean, #176b73);
    background: #d5e9e399;
    color: var(--ss-coastal, #123b4a);
  }

  .dest-chip input {
    accent-color: var(--ss-ocean, #176b73);
  }

  .dest-name {
    font-weight: 600;
  }

  .dest-code {
    font-size: 11px;
    opacity: 0.75;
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

  :global(body:has(dialog.route-dialog[open])) {
    overflow: hidden;
  }
</style>
