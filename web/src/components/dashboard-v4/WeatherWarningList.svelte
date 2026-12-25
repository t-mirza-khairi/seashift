<script lang="ts">
  import Badge from "../ui/Badge.svelte";
  import { formatWaveMax, warningLabel } from "../../lib/mappers/weather";
  import type { WeatherCardData } from "../../lib/types/dashboard";

  let { data }: { data: WeatherCardData } = $props();
  const old = $derived(data.stale && data.fetched_at !== null);
  // Gabungkan peringatan duplikat dari beberapa wilayah BMKG, ambil gelombang tertinggi per Perairan.
  const uniqueWarnings = $derived.by(() => {
    const byArea = new Map<string, (typeof data.warnings)[number]>();
    for (const w of data.warnings) {
      const prev = byArea.get(w.sea_area_name);
      if (!prev || w.wave_max_m > prev.wave_max_m) {
        byArea.set(w.sea_area_name, w);
      }
    }
    return Array.from(byArea.values());
  });
</script>

<div class="weather-list">
  <p class="meta">
    {data.updatedAt} · Sumber {data.source}
    {#if old}<Badge tone="danger">Data lama</Badge>{/if}
  </p>

  {#if data.fetched_at === null}
    <p class="empty">Belum ada snapshot BMKG yang tersimpan. Data muncul setelah polling pertama berhasil.</p>
  {:else if data.warnings.length === 0}
    <p class="empty">Tidak ada peringatan gelombang menurut data snapshot ini.</p>
  {:else}
    <div class="scroll">
      <table>
        <caption class="sr-only">Peringatan gelombang per Perairan</caption>
        <thead>
          <tr><th scope="col">Perairan</th><th scope="col">Kategori</th><th scope="col">Gelombang</th></tr>
        </thead>
        <tbody>
          {#each uniqueWarnings as warning (warning.sea_area_name)}
            <tr class={{ current: warning.sea_area_name === data.seaArea }}>
              <th scope="row">{warning.sea_area_name}</th>
              <td>{warningLabel(warning.category)}</td>
              <td>{formatWaveMax(warning.wave_max_m)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

  <p class="note">
    Informasi BMKG adalah bahan evaluasi. Keputusan berlayar ada pada KSOP/Syahbandar dan nakhoda.
  </p>
</div>

<style>
  .weather-list { display: grid; gap: 14px; }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; color: var(--ss-muted); font-size: 13px; }
  .empty { padding: 18px; border-radius: 14px; background: var(--ss-warm); font-size: 14px; }
  .scroll { overflow-x: auto; border: 1px solid var(--ss-line); border-radius: 14px; }
  table { width: 100%; border-collapse: collapse; font-size: 14px; }
  th, td { padding: 11px 14px; text-align: left; border-bottom: 1px solid var(--ss-line); }
  td:last-child { white-space: nowrap; }
  @media (max-width: 480px) { th, td { padding: 10px; font-size: 13px; } }
  thead th { font-size: 12px; font-weight: 600; color: var(--ss-muted); background: var(--ss-warm); }
  tbody tr:last-child > * { border-bottom: 0; }
  tbody th { font-weight: 600; }
  tr.current { background: #d5e9e366; }
  .note { font-size: 13px; color: var(--ss-muted); }
</style>
