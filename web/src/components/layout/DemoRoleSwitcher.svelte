<script lang="ts">
  import ConfirmDeleteDialog from "../ui/ConfirmDeleteDialog.svelte";
  import type { DemoParticipantLink, DemoView } from "../../lib/demoSwitcher";

  let {
    active,
    switching = false,
    resetting = false,
    notice = "",
    error = "",
    participantLinks = [],
    activeToken = null,
    isPreview = false,
    compact = false,
    onSelect,
    onSelectParticipant,
    onReset,
  }: {
    active: DemoView;
    switching?: boolean;
    resetting?: boolean;
    notice?: string;
    error?: string;
    participantLinks?: DemoParticipantLink[];
    activeToken?: string | null;
    isPreview?: boolean;
    compact?: boolean;
    onSelect: (view: DemoView) => void;
    onSelectParticipant?: (token: string) => void;
    onReset: () => Promise<void>;
  } = $props();

  let confirmOpen = $state(false);

  async function confirmReset() {
    await onReset();
    confirmOpen = false;
  }

  const options: { value: DemoView; label: string }[] = [
    { value: "owner", label: "Owner" },
    { value: "admin_ops", label: "Admin Ops" },
    { value: "participant", label: "Peserta" },
  ];
</script>

<aside class={["demo-bar", { compact }]} aria-label="Pemindah peran demo">
  <div class="inner">
    <div class="meta">
      <span class="pill">Mode Demo</span>
      <span class="label">Lihat sebagai:</span>
    </div>

    <div class="controls">
      <div class="segmented" role="group" aria-label="Pilih tampilan peran">
        {#each options as option (option.value)}
          <button
            type="button"
            class={["choice", { current: active === option.value }]}
            aria-pressed={active === option.value}
            disabled={switching}
            onclick={() => onSelect(option.value)}
          >
            {option.label}
          </button>
        {/each}
      </div>

      {#if active === "participant"}
        {#if participantLinks.length > 1 && onSelectParticipant}
          <select
            class="participant-select"
            aria-label="Pilih Tautan Opsi Peserta"
            value={activeToken ?? participantLinks[0].token}
            disabled={switching}
            onchange={(event) => onSelectParticipant(event.currentTarget.value)}
          >
            {#each participantLinks as link (link.token)}
              <option value={link.token}>{link.participantName}</option>
            {/each}
          </select>
        {:else if participantLinks.length === 1}
          <span class="hint">Tautan: {participantLinks[0].participantName}</span>
        {:else if isPreview}
          <span class="hint">Pratinjau contoh (belum ada Kasus disetujui)</span>
        {/if}
      {/if}

      {#if switching}
        <span class="status" role="status">Memindahkan…</span>
      {:else if notice}
        <span class="status" role="status">{notice}</span>
      {/if}

      <button type="button" class="reset" disabled={switching || resetting} onclick={() => (confirmOpen = true)}>
        Ulangi demo
      </button>
    </div>
  </div>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</aside>

<ConfirmDeleteDialog
  open={confirmOpen}
  eyebrow="Data demo bersama"
  title="Ulangi demo dari awal?"
  description="Data demo dipakai bersama semua pengunjung. Semua Kasus, pesan, dan perubahan data di Operator demo akan dihapus, termasuk milik orang lain yang sedang mencoba. Anda tetap masuk."
  confirmLabel="Ya, ulangi demo"
  loading={resetting}
  onClose={() => (confirmOpen = false)}
  onConfirm={confirmReset}
/>

<style>
  .demo-bar {
    background: #eaf5f2;
    border-bottom: 1px solid #c5e0d9;
    padding: 9px 3%;
    color: var(--ss-coastal);
    font-size: 13px;
  }

  .demo-bar.compact {
    border: 1px solid #c5e0d9;
    border-radius: 16px;
    padding: 10px 12px;
    box-shadow: var(--ss-shadow-control);
  }

  .inner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 14px;
    max-width: 1480px;
    margin-inline: auto;
  }

  .meta,
  .controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .pill {
    display: inline-flex;
    align-items: center;
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--ss-coastal);
    color: white;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.02em;
  }

  .label,
  .hint,
  .status {
    color: var(--ss-muted);
    font-size: 12.5px;
    font-weight: 500;
  }

  .segmented {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 3px;
    padding: 3px;
    border-radius: 11px;
    background: white;
    border: 1px solid #c5e0d9;
  }

  .choice {
    min-height: 32px;
    padding: 4px 12px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--ss-coastal);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    transition: background-color var(--ss-motion), color var(--ss-motion);
  }

  .choice:hover:not(:disabled):not(.current) {
    background: #eff7f4;
    color: var(--ss-ocean);
  }

  .choice.current {
    background: var(--ss-ocean);
    color: white;
  }

  .reset {
    min-height: 36px;
    padding: 4px 12px;
    border: 1px solid #c5e0d9;
    border-radius: 9px;
    background: white;
    color: var(--ss-ocean);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .reset:hover:not(:disabled) {
    background: #eff7f4;
  }

  .reset:focus-visible,
  .choice:focus-visible,
  .participant-select:focus-visible {
    outline: 2px solid var(--ss-ocean);
    outline-offset: 2px;
  }

  .reset:disabled,
  .choice:disabled,
  .participant-select:disabled {
    opacity: 0.65;
    cursor: wait;
  }

  .participant-select {
    min-height: 36px;
    max-width: 220px;
    padding: 4px 10px;
    border: 1px solid #c5e0d9;
    border-radius: 9px;
    background: white;
    color: var(--ss-coastal);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .error {
    max-width: 1480px;
    margin: 6px auto 0;
    color: var(--ss-danger);
    font-size: 12.5px;
    font-weight: 600;
  }
</style>
