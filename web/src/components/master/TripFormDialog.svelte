<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import type { Route, VendorCost, Vessel } from "../../lib/api/master";

  let {
    open,
    editing = false,
    live = false,
    saving = false,
    formError = "",
    routesList = [],
    vessels = [],
    routeId = $bindable(""),
    vesselId = $bindable(""),
    departureLocal = $bindable(""),
    vendorCosts = $bindable<VendorCost[]>([]),
    onClose,
    onCancel,
    onSubmit,
    onAddVendorCost,
    onRemoveVendorCost,
  }: {
    open: boolean;
    editing?: boolean;
    live?: boolean;
    saving?: boolean;
    formError?: string;
    routesList: Route[];
    vessels: Vessel[];
    routeId: string;
    vesselId: string;
    departureLocal: string;
    vendorCosts: VendorCost[];
    /** Dialog tertutup lewat cara apa pun. Isian Trip baru harus tetap tersimpan. */
    onClose: () => void;
    /** Tombol Batal: pengguna sengaja membuang isian. */
    onCancel: () => void;
    onSubmit: (event: SubmitEvent) => void;
    onAddVendorCost: () => void;
    onRemoveVendorCost: (index: number) => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();
  let departureInput = $state<HTMLInputElement>();
  let departureError = $state("");

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });

  function handleClose() {
    // Browser tetap menutup dialog pada Esc kedua walau oncancel dicegah.
    if (saving) {
      dialog?.showModal();
      return;
    }
    departureError = "";
    onClose();
  }

  function handleSubmit(event: SubmitEvent) {
    if (!departureLocal) {
      event.preventDefault();
      departureError = "Isi tanggal dan jam berangkat.";
      departureInput?.focus();
      return;
    }
    onSubmit(event);
  }
</script>

<!-- Klik di luar dialog tidak menutupnya, supaya isian tidak hilang tanpa sengaja. -->
<dialog
  bind:this={dialog}
  aria-labelledby="trip-form-dialog-title"
  closedby="closerequest"
  oncancel={(event) => {
    if (saving) event.preventDefault();
  }}
  onclose={handleClose}
  class="trip-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div>
        <p class="eyebrow">{editing ? "Ubah jadwal" : "Jadwal baru"}</p>
        <h2 id="trip-form-dialog-title">
          {editing ? "Ubah Jadwal Trip" : "Tambah Trip Baru"}
        </h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup form trip"
        disabled={saving}
        onclick={() => dialog?.close()}
      >
        <Icon name="close" size={18} />
      </button>
    </header>

    <form id="trip-form" onsubmit={handleSubmit} class="dialog-body" novalidate>
      <p class="hint">
        Waktu keberangkatan menggunakan zona WIB. Biaya vendor dipakai agen untuk Simulasi Kas.
      </p>

      {#if !live}
        <p class="sim-banner">
          Mode simulasi aktif. Masuk ke akun Operator untuk menyimpan Trip ke server.
        </p>
      {/if}

      <div class="field">
        <label for="trip-route">Rute</label>
        <select
          id="trip-route"
          bind:value={routeId}
          disabled={!live || saving || routesList.length === 0}
        >
          {#if routesList.length === 0}
            <option value="">Belum ada Rute</option>
          {:else}
            {#each routesList as route (route.id)}
              <option value={route.id}>{route.name}</option>
            {/each}
          {/if}
        </select>
      </div>

      <div class="field">
        <label for="trip-vessel">Kapal</label>
        <select
          id="trip-vessel"
          bind:value={vesselId}
          disabled={!live || saving || vessels.length === 0}
        >
          {#if vessels.length === 0}
            <option value="">Belum ada Kapal</option>
          {:else}
            {#each vessels as vessel (vessel.id)}
              <option value={vessel.id}>{vessel.name} ({vessel.capacity} org)</option>
            {/each}
          {/if}
        </select>
      </div>

      <div class="field">
        <label for="trip-departure">Waktu Berangkat (WIB)</label>
        <input
          id="trip-departure"
          type="datetime-local"
          max="9999-12-31T23:59"
          bind:this={departureInput}
          bind:value={departureLocal}
          oninput={() => (departureError = "")}
          aria-invalid={departureError ? "true" : undefined}
          aria-describedby={departureError ? "trip-departure-error" : undefined}
          disabled={!live || saving}
        />
        {#if departureError}
          <p id="trip-departure-error" class="field-error">{departureError}</p>
        {/if}
      </div>

      <div class="vendor-box">
        <div class="vendor-head">
          <div>
            <h3>Biaya Vendor (opsional)</h3>
            <p>Katering, BBM, atau sewa alat bila Trip batal.</p>
          </div>
          <Button size="sm" variant="secondary" onclick={onAddVendorCost} disabled={!live || saving}>
            <Icon name="plus" size={14} />
            Tambah
          </Button>
        </div>

        {#if vendorCosts.length > 0}
          <div class="vendor-list">
            {#each vendorCosts as cost, idx (idx)}
              <div class="vendor-item">
                <input
                  type="text"
                  bind:value={cost.name}
                  placeholder="Nama biaya (mis. Katering)"
                  aria-label="Nama biaya vendor"
                  disabled={!live || saving}
                />
                <div class="vendor-row">
                  <input
                    type="number"
                    min="0"
                    step="1000"
                    bind:value={cost.amount}
                    placeholder="Nominal (Rp)"
                    aria-label="Nominal biaya vendor"
                    disabled={!live || saving}
                  />
                  <label class="refund-check">
                    <input
                      type="checkbox"
                      bind:checked={cost.refundable}
                      disabled={!live || saving}
                    />
                    <span>Refundable</span>
                  </label>
                  <button
                    type="button"
                    class="remove-cost"
                    onclick={() => onRemoveVendorCost(idx)}
                    disabled={saving}
                    aria-label="Hapus biaya vendor"
                  >
                    Hapus
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>

      {#if formError}
        <p role="alert" class="error-box">{formError}</p>
      {/if}
    </form>

    <footer class="dialog-footer">
      <Button variant="secondary" onclick={onCancel} disabled={saving} class="flex-1">
        Batal
      </Button>
      <Button type="submit" form="trip-form" loading={saving} disabled={!live} class="flex-1">
        {editing ? "Simpan Perubahan" : "Tambah Trip"}
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .trip-dialog {
    margin: auto;
    width: min(480px, calc(100vw - 24px));
    max-height: min(88dvh, 720px);
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 24px 64px #123b4a42;
    overflow: hidden;
  }

  .trip-dialog::backdrop {
    background: #123b4a7a;
    backdrop-filter: blur(2px);
  }

  .dialog-shell {
    display: flex;
    flex-direction: column;
    max-height: min(88dvh, 720px);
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

  .field input[aria-invalid="true"] {
    border-color: #b91c1c;
  }

  .field-error {
    font-size: 12.5px;
    font-weight: 500;
    color: #b91c1c;
  }

  .vendor-box {
    border-radius: 14px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-warm, #faf9f4);
    padding: 12px;
  }

  .vendor-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .vendor-head h3 {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ss-coastal, #123b4a);
  }

  .vendor-head p {
    font-size: 11px;
    color: var(--ss-muted, #526977);
  }

  .vendor-list {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .vendor-item {
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-radius: 11px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: #ffffff;
    padding: 10px;
  }

  .vendor-item input[type="text"],
  .vendor-item input[type="number"] {
    width: 100%;
    min-height: 38px;
    border-radius: 8px;
    border: 1px solid var(--ss-line, #dce5e8);
    padding: 6px 10px;
    font-size: 13px;
    color: var(--ss-coastal, #123b4a);
  }

  .vendor-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .vendor-row input[type="number"] {
    flex: 1;
    min-width: 0;
  }

  .refund-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--ss-coastal, #123b4a);
    white-space: nowrap;
  }

  .refund-check input {
    accent-color: var(--ss-ocean, #176b73);
  }

  .remove-cost {
    font-size: 12px;
    font-weight: 600;
    color: #ad3737;
    padding: 6px 8px;
    border-radius: 8px;
    cursor: pointer;
  }

  .remove-cost:hover {
    background: #ffeded;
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

  :global(body:has(dialog.trip-dialog[open])) {
    overflow: hidden;
  }
</style>
