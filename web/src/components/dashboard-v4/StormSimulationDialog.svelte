<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import { ApiError } from "../../lib/api/client";
  import {
    STORM_CATEGORIES, STORM_SEA_AREAS, runOnce, startStormSimulation, stormErrorMessage,
    type StormCategory, type StormSeaAreaOption,
  } from "../../lib/api/triggers";
  import { formatWaveMax, warningLabel, waveMaxForCategory } from "../../lib/mappers/weather";

  let {
    open,
    authenticated = true,
    seaAreas = STORM_SEA_AREAS,
    onClose,
    onStarted,
  }: {
    open: boolean;
    authenticated?: boolean;
    seaAreas?: readonly StormSeaAreaOption[];
    onClose: () => void;
    onStarted: (result: { caseId: string }) => void;
  } = $props();

  const areaOptions = $derived(seaAreas.length > 0 ? seaAreas : STORM_SEA_AREAS);

  let dialog = $state<HTMLDialogElement>();
  let seaAreaQuery = $state("");
  let seaAreaCode = $state<string>(STORM_SEA_AREAS[0].code);
  let category = $state<StormCategory>("sedang");
  let pending = $state(false);
  let error = $state<string | null>(null);

  const filteredAreas = $derived.by(() => {
    const q = seaAreaQuery.trim().toLowerCase();
    if (!q) return areaOptions;
    const matches = areaOptions.filter((area) => area.name.toLowerCase().includes(q));
    if (seaAreaCode && !matches.some((a) => a.code === seaAreaCode)) {
      const selected = areaOptions.find((a) => a.code === seaAreaCode);
      if (selected) return [selected, ...matches];
    }
    return matches;
  });

  $effect(() => {
    if (!areaOptions.some((a) => a.code === seaAreaCode) && areaOptions.length > 0) {
      seaAreaCode = areaOptions[0].code;
    }
  });

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      error = null;
      seaAreaQuery = "";
      dialog.showModal();
    }
    if (!open && dialog.open) dialog.close();
  });

  // runOnce: klik ganda saat request berjalan tidak mengirim POST kedua.
  const submit = runOnce(async () => {
    error = null;
    if (!authenticated) {
      error = "Silakan masuk terlebih dahulu untuk menjalankan Simulasi Badai.";
      return;
    }
    pending = true;
    try {
      const { case_id } = await startStormSimulation({ sea_area_code: seaAreaCode, category });
      dialog?.close();
      onStarted({ caseId: case_id });
    } catch (e) {
      error = e instanceof ApiError ? stormErrorMessage(e) : "Simulasi Badai gagal dijalankan.";
    } finally {
      pending = false;
    }
  });

  function categoryWaveText(item: StormCategory): string | null {
    const maxM = waveMaxForCategory(item);
    return maxM !== null ? formatWaveMax(maxM) : null;
  }

  function cancel(event: Event) {
    if (pending) event.preventDefault();
  }
</script>

<dialog bind:this={dialog} aria-labelledby="storm-title" aria-describedby="storm-note"
  closedby={pending ? "none" : "any"} oncancel={cancel} onclose={onClose}>
  <form method="dialog" onsubmit={(event) => { event.preventDefault(); void submit(); }}>
    <header>
      <div>
        <p class="eyebrow"><Icon name="storm" size={14} />Pemicu buatan</p>
        <h2 id="storm-title">Simulasi Badai</h2>
      </div>
      <Button variant="ghost" size="sm" aria-label="Tutup Simulasi Badai" disabled={pending}
        onclick={() => dialog?.close()}>
        <Icon name="close" />
      </Button>
    </header>

    <p id="storm-note" class="note">
      Simulasi ini mengirim peringatan gelombang buatan ke server untuk menguji penanganan Trip Terdampak
      dalam 72 jam ke depan. Tidak ada pesan atau transaksi yang dikirim.
    </p>

    <label class="field">
      <span>Perairan BMKG ({areaOptions.length} pilihan)</span>
      {#if areaOptions.length > 8}
        <input
          type="search"
          class="area-search"
          bind:value={seaAreaQuery}
          placeholder="Cari nama perairan BMKG…"
          disabled={pending}
          aria-label="Cari perairan BMKG"
        />
      {/if}
      <select bind:value={seaAreaCode} disabled={pending}>
        {#each filteredAreas as area (area.code)}
          <option value={area.code}>
            {area.name}{area.tripCount && area.tripCount > 0 ? ` — ${area.tripCount} Trip` : ""}
          </option>
        {/each}
      </select>
    </label>

    <fieldset class="field" disabled={pending}>
      <legend>Kategori gelombang</legend>
      <div class="options">
        {#each STORM_CATEGORIES as item (item)}
          <label class="option">
            <input type="radio" name="storm-category" value={item} bind:group={category} />
            <span class="option-text">
              <strong>{warningLabel(item)}</strong>
              {#if categoryWaveText(item)}<small>{categoryWaveText(item)}</small>{/if}
            </span>
          </label>
        {/each}
      </div>
    </fieldset>

    {#if !authenticated}
      <p class="warn" role="note">Anda belum masuk. Masuk dengan akun Operator untuk menjalankan Simulasi Badai.</p>
    {/if}
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    <footer>
      <Button variant="secondary" disabled={pending} onclick={() => dialog?.close()}>Batal</Button>
      <Button type="submit" loading={pending} disabled={!authenticated}>
        {pending ? "Menjalankan…" : "Jalankan Simulasi"}
      </Button>
    </footer>
  </form>
</dialog>

<style>
  dialog {
    margin: auto; width: min(520px, calc(100vw - 24px)); max-height: calc(100dvh - 32px);
    padding: 22px; border: 0; border-radius: var(--ss-radius-card);
    background: var(--ss-surface); color: var(--ss-coastal); box-shadow: 0 24px 60px #123b4a40;
  }
  dialog::backdrop { background: #123b4a77; }
  form { display: grid; gap: 16px; }
  header { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  .eyebrow {
    display: flex; align-items: center; gap: 6px; font-size: 11px; font-weight: 700;
    letter-spacing: 1.4px; text-transform: uppercase; color: var(--ss-ocean);
  }
  h2 { font-size: 20px; font-weight: 700; letter-spacing: -.02em; }
  .note { font-size: 13px; color: var(--ss-muted); }
  .field { display: grid; gap: 6px; border: 0; padding: 0; margin: 0; min-width: 0; }
  .field > span, legend { font-size: 13px; font-weight: 600; margin-bottom: 6px; }
  select, .area-search {
    min-height: 42px; padding: 0 12px; border: 1px solid var(--ss-line);
    border-radius: var(--ss-radius-control); background: var(--ss-surface); font-size: 14px; width: 100%;
  }
  .area-search { min-height: 36px; font-size: 13px; background: #f6f9f8; }
  .options { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .option {
    display: flex; align-items: center; gap: 8px; min-height: 48px; padding: 8px 12px;
    border: 1px solid var(--ss-line); border-radius: var(--ss-radius-control); cursor: pointer; font-size: 14px;
  }
  .option-text { display: grid; gap: 1px; }
  .option-text strong { font-size: 13px; font-weight: 600; }
  .option-text small { font-size: 11.5px; color: var(--ss-muted); font-weight: 400; }
  .option:has(input:checked) { border-color: var(--ss-ocean); background: #d5e9e366; }
  .option:has(input:focus-visible) { outline: 3px solid var(--ss-aqua); outline-offset: 2px; }
  input[type="radio"] { accent-color: var(--ss-ocean); }
  .warn { padding: 10px 12px; border-radius: 12px; background: #fdf3df; font-size: 13px; }
  .error { padding: 10px 12px; border-radius: 12px; background: #fbe9e9; color: #8f2f2f; font-size: 13px; }
  footer { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
  @media (max-width: 480px) {
    dialog { padding: 16px; }
    .options { grid-template-columns: minmax(0, 1fr); }
    footer :global(button) { flex: 1 1 100%; }
  }
  :global(body:has(dialog[aria-labelledby="storm-title"][open])) { overflow: hidden; }
</style>
