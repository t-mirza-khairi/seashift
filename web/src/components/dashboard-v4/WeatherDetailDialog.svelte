<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import WeatherWarningList from "./WeatherWarningList.svelte";
  import type { WeatherCardData } from "../../lib/types/dashboard";

  let { data, open, onClose, onOpenPage }: {
    data: WeatherCardData;
    open: boolean;
    onClose: () => void;
    onOpenPage: () => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();

  // showModal() memberi fokus terkunci, Escape, dan pengembalian fokus ke tombol pemicu.
  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
  });
</script>

<dialog bind:this={dialog} aria-labelledby="weather-detail-title" closedby="any" onclose={onClose}>
  <header>
    <div>
      <p class="eyebrow">Detail cuaca</p>
      <h2 id="weather-detail-title">{data.seaArea}</h2>
    </div>
    <Button variant="ghost" size="sm" aria-label="Tutup detail cuaca" onclick={() => dialog?.close()}>
      <Icon name="close" />
    </Button>
  </header>
  <WeatherWarningList {data} pageSize={5} />
  <footer>
    <Button variant="secondary" onclick={() => dialog?.close()}>Tutup</Button>
    <Button onclick={() => { dialog?.close(); onOpenPage(); }}>
      Buka halaman Cuaca & Maklumat <Icon name="chevron-right" size={14} />
    </Button>
  </footer>
</dialog>

<style>
  dialog {
    margin: auto; width: min(640px, calc(100vw - 24px)); max-height: calc(100dvh - 32px);
    padding: 22px; border: 0; border-radius: var(--ss-radius-card);
    background: var(--ss-surface); color: var(--ss-coastal); box-shadow: 0 24px 60px #123b4a40;
  }
  dialog[open] { display: grid; gap: 18px; }
  dialog::backdrop { background: #123b4a77; }
  header { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  .eyebrow { font-size: 11px; font-weight: 700; letter-spacing: 1.4px; text-transform: uppercase; color: var(--ss-ocean); }
  h2 { font-size: 20px; font-weight: 700; letter-spacing: -.02em; }
  footer { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
  @media (max-width: 480px) {
    dialog { padding: 16px; }
    footer :global(button) { flex: 1 1 100%; }
  }
  :global(body:has(dialog[aria-labelledby="weather-detail-title"][open])) { overflow: hidden; }
</style>
