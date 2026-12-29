<script lang="ts">
  import { tick } from "svelte";
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import { wibLocalInputToIso, type Route, type VendorCost, type Vessel } from "../../lib/api/master";
  import { caseStatusGlyph, caseStatusLabel, caseStatusTone } from "../../lib/caseLabels";
  import { follow, routes } from "../../lib/config/navigation";
  import { formatTripDate, formatTripTime } from "../../lib/format";
  import { caseLocksTrip, type ActiveCase } from "../../lib/tripList";

  let {
    open,
    editing = false,
    subject = "",
    activeCase,
    caseUnknown = false,
    participantCount,
    live = false,
    saving = false,
    formError = "",
    routesList = [],
    vessels = [],
    routeId = $bindable(""),
    vesselId = $bindable(""),
    departureLocal = $bindable(""),
    vendorCosts = $bindable<VendorCost[]>([]),
    onNavigate,
    onClose,
    onCancel,
    onSubmit,
    onAddVendorCost,
    onRemoveVendorCost,
  }: {
    open: boolean;
    editing?: boolean;
    /** Rute dan waktu berangkat Trip yang sedang diubah, sebelum perubahan. */
    subject?: string;
    activeCase?: ActiveCase;
    /** Data Kasus belum atau gagal dimuat, jadi belum pasti Trip ini bebas dari Kasus. */
    caseUnknown?: boolean;
    /** Kosong berarti jumlahnya belum atau gagal dimuat. */
    participantCount?: number;
    live?: boolean;
    saving?: boolean;
    formError?: string;
    routesList: Route[];
    vessels: Vessel[];
    routeId: string;
    vesselId: string;
    departureLocal: string;
    vendorCosts: VendorCost[];
    onNavigate?: (path: string) => void;
    /** Dialog tertutup lewat cara apa pun. Isian Trip baru harus tetap tersimpan. */
    onClose: () => void;
    /** Tombol Batal: pengguna sengaja membuang isian. */
    onCancel: () => void;
    onSubmit: (event: SubmitEvent) => void;
    onAddVendorCost: () => void;
    onRemoveVendorCost: (index: number) => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();
  let routeSelect = $state<HTMLSelectElement>();
  let vesselSelect = $state<HTMLSelectElement>();
  let departureInput = $state<HTMLInputElement>();
  let pastDateActions = $state<HTMLDivElement>();
  let routeError = $state("");
  let vesselError = $state("");
  let departureError = $state("");
  let confirmingPast = $state(false);
  const departure = $derived(wibLocalInputToIso(departureLocal));
  const locked = $derived(editing && activeCase !== undefined && caseLocksTrip(activeCase.status));
  const fieldsDisabled = $derived(!live || saving || locked);
  const participantSummary = $derived(
    participantCount === undefined ? "jumlah Peserta yang belum termuat" : `${participantCount} Peserta`,
  );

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
    routeError = vesselError = departureError = "";
    confirmingPast = false;
    onClose();
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (locked) return;
    routeError = routeId ? "" : routesList.length > 0 ? "Pilih Rute untuk Trip ini." : "Belum ada Rute. Tambahkan dulu di halaman Rute.";
    vesselError = vesselId ? "" : vessels.length > 0 ? "Pilih Kapal untuk Trip ini." : "Belum ada Kapal. Tambahkan dulu di halaman Kapal.";
    departureError = departureLocal ? "" : "Isi tanggal dan jam berangkat.";
    if (routeError || vesselError || departureError) {
      confirmingPast = false;
      const invalid = routeError ? routeSelect : vesselError ? vesselSelect : departureInput;
      invalid?.focus();
      // Pilihan yang nonaktif (belum ada Rute atau Kapal) tidak bisa difokus, jadi digulir sendiri.
      invalid?.scrollIntoView({ block: "center" });
      return;
    }
    if (!confirmingPast && Date.parse(departure) < Date.now()) {
      confirmingPast = true;
      await tick();
      pastDateActions?.querySelector<HTMLButtonElement>("button:last-child")?.focus();
      return;
    }
    confirmingPast = false;
    onSubmit(event);
  }

  function fixDate() {
    confirmingPast = false;
    departureInput?.focus();
  }
</script>

<!-- Klik di luar dialog tidak menutupnya, supaya isian tidak hilang tanpa sengaja. -->
<dialog
  bind:this={dialog}
  aria-labelledby="trip-form-dialog-title"
  aria-describedby={locked ? "trip-form-lock-reason" : undefined}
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
        {#if subject}
          <p class="subject">{subject}</p>
        {/if}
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
      {#if activeCase}
        <div class="case-warning">
          <Badge tone={caseStatusTone(activeCase.status)} glyph={caseStatusGlyph(activeCase.status)}>
            Kasus: {caseStatusLabel(activeCase.status)}
          </Badge>
          <p id={locked ? "trip-form-lock-reason" : undefined}>
            {#if locked}
              Trip ini sedang ditangani Kasus ({caseStatusLabel(activeCase.status)}), dengan {participantSummary}.
              Rute, Kapal, waktu berangkat, dan Biaya Vendor dikunci selama Kasus masih berjalan.
            {:else}
              Trip ini berada di Kasus {caseStatusLabel(activeCase.status)}, dengan {participantSummary}.
              Rute, Kapal, waktu berangkat, dan Biaya Vendor tetap bisa diubah.
            {/if}
          </p>
          <a
            href={`${routes["pusat-ai"]}/${activeCase.id}`}
            onclick={(event) => follow(event, (path) => onNavigate?.(path))}
          >
            Buka Kasus
          </a>
        </div>
      {:else if caseUnknown}
        <p class="case-warning">
          Status Kasus belum termuat, jadi belum pasti Trip ini bebas dari Kasus aktif. Periksa dulu sebelum mengubahnya.
        </p>
      {/if}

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
          bind:this={routeSelect}
          bind:value={routeId}
          onchange={() => (routeError = "")}
          aria-invalid={routeError ? "true" : undefined}
          aria-describedby={routeError ? "trip-route-error" : undefined}
          disabled={fieldsDisabled || routesList.length === 0}
        >
          {#if routesList.length === 0}
            <option value="">Belum ada Rute</option>
          {:else}
            <option value="">Pilih Rute</option>
            {#each routesList as route (route.id)}
              <option value={route.id}>{route.name}</option>
            {/each}
          {/if}
        </select>
        {#if routeError}
          <p id="trip-route-error" role="alert" class="field-error">{routeError}</p>
        {/if}
      </div>

      <div class="field">
        <label for="trip-vessel">Kapal</label>
        <select
          id="trip-vessel"
          bind:this={vesselSelect}
          bind:value={vesselId}
          onchange={() => (vesselError = "")}
          aria-invalid={vesselError ? "true" : undefined}
          aria-describedby={vesselError ? "trip-vessel-error" : undefined}
          disabled={fieldsDisabled || vessels.length === 0}
        >
          {#if vessels.length === 0}
            <option value="">Belum ada Kapal</option>
          {:else}
            <option value="">Pilih Kapal</option>
            {#each vessels as vessel (vessel.id)}
              <option value={vessel.id}>{vessel.name} ({vessel.capacity} org)</option>
            {/each}
          {/if}
        </select>
        {#if vesselError}
          <p id="trip-vessel-error" role="alert" class="field-error">{vesselError}</p>
        {/if}
      </div>

      <div class="field">
        <label for="trip-departure">Waktu Berangkat (WIB)</label>
        <input
          id="trip-departure"
          type="datetime-local"
          max="9999-12-31T23:59"
          bind:this={departureInput}
          bind:value={departureLocal}
          oninput={() => {
            departureError = "";
            confirmingPast = false;
          }}
          aria-invalid={departureError ? "true" : undefined}
          aria-describedby={departureError ? "trip-departure-error" : undefined}
          disabled={fieldsDisabled}
        />
        {#if departureError}
          <p id="trip-departure-error" role="alert" class="field-error">{departureError}</p>
        {/if}
      </div>

      <div class="vendor-box">
        <div class="vendor-head">
          <div>
            <h3>Biaya Vendor (opsional)</h3>
            <p>Katering, BBM, atau sewa alat bila Trip batal.</p>
          </div>
          <Button size="sm" variant="secondary" onclick={onAddVendorCost} disabled={fieldsDisabled}>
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
                  disabled={fieldsDisabled}
                />
                <div class="vendor-row">
                  <input
                    type="number"
                    min="0"
                    step="1000"
                    bind:value={cost.amount}
                    placeholder="Nominal (Rp)"
                    aria-label="Nominal biaya vendor"
                    disabled={fieldsDisabled}
                  />
                  <label class="refund-check">
                    <input
                      type="checkbox"
                      bind:checked={cost.refundable}
                      disabled={fieldsDisabled}
                    />
                    <span>Refundable</span>
                  </label>
                  <button
                    type="button"
                    class="remove-cost"
                    onclick={() => onRemoveVendorCost(idx)}
                    disabled={fieldsDisabled}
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
    </form>

    <!-- Pesan ada di luar form yang bergulir, supaya selalu terlihat di atas tombol simpan. -->
    <footer class="dialog-footer">
      {#if confirmingPast && !locked}
        <p role="alert" class="notice past-notice">
          Waktu berangkat {formatTripDate(departure)}, {formatTripTime(departure)} sudah lewat. Tetap simpan?
        </p>
        <!-- "Perbaiki" menempati posisi tombol simpan, supaya klik ganda tidak ikut mengonfirmasi. -->
        <div bind:this={pastDateActions} class="dialog-actions">
          <Button type="submit" form="trip-form" variant="secondary" class="flex-1">Tetap Simpan</Button>
          <Button onclick={fixDate} class="flex-1">Perbaiki Waktu</Button>
        </div>
      {:else}
        {#if formError && !routeError && !vesselError && !departureError}
          <p role="alert" class="notice error-box">{formError}</p>
        {/if}
        <div class="dialog-actions">
          <Button variant="secondary" onclick={onCancel} disabled={saving} class="flex-1">
            {locked ? "Tutup" : "Batal"}
          </Button>
          <Button type="submit" form="trip-form" loading={saving} disabled={!live || locked} class="flex-1">
            {editing ? "Simpan Perubahan" : "Tambah Trip"}
          </Button>
        </div>
      {/if}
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

  .subject {
    margin-top: 2px;
    font-size: 13px;
    color: var(--ss-muted, #526977);
    overflow-wrap: anywhere;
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

  .case-warning {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    border: 1px solid #ecd3a2;
    background: #fff8e8;
    border-radius: 11px;
    padding: 10px 12px;
    font-size: 12.5px;
    line-height: 1.45;
  }

  .case-warning a {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    margin-block: -8px;
    font-weight: 600;
    color: var(--ss-ocean, #176b73);
    text-decoration: underline;
    text-underline-offset: 4px;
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

  .field select[aria-invalid="true"],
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

  .vendor-item input[type="text"]:disabled,
  .vendor-item input[type="number"]:disabled {
    background: var(--ss-warm, #faf9f4);
    opacity: 0.75;
    cursor: not-allowed;
  }

  .remove-cost {
    font-size: 12px;
    font-weight: 600;
    color: #ad3737;
    padding: 6px 8px;
    border-radius: 8px;
    cursor: pointer;
  }

  .remove-cost:enabled:hover {
    background: #ffeded;
  }

  .remove-cost:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .notice {
    margin-bottom: 12px;
    border-radius: 11px;
    border: 1px solid;
    padding: 10px 12px;
    font-size: 12.5px;
    font-weight: 500;
  }

  .error-box {
    border-color: #fecaca;
    background: #fef2f2;
    color: #b91c1c;
  }

  .past-notice {
    border-color: #ecd3a2;
    background: #fff8e8;
    color: #7a4a0c;
  }

  .dialog-actions {
    display: flex;
    gap: 10px;
  }

  .dialog-footer {
    padding: 14px 18px calc(14px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-surface, #ffffff);
  }

  :global(body:has(dialog.trip-dialog[open])) {
    overflow: hidden;
  }
</style>
