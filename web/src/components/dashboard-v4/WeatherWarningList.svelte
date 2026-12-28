<script lang="ts">
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import {
    buildPageNumbers,
    dedupeWarningsByArea,
    filterWeatherWarnings,
    formatWaveMax,
    normalizeSeaAreaName,
    warningLabel,
    warningTone,
  } from "../../lib/mappers/weather";
  import type { WeatherCardData } from "../../lib/types/dashboard";

  let {
    data,
    pageSize = 10,
  }: {
    data: WeatherCardData;
    pageSize?: number;
  } = $props();

  let searchQuery = $state("");
  let currentPage = $state(1);

  const old = $derived(data.stale && data.fetched_at !== null);
  const activeAreaNorm = $derived(normalizeSeaAreaName(data.seaArea));
  const uniqueWarnings = $derived(dedupeWarningsByArea(data.warnings, data.seaArea));
  const trimmedQuery = $derived(searchQuery.trim());
  const filteredWarnings = $derived(filterWeatherWarnings(uniqueWarnings, trimmedQuery));

  const totalPages = $derived(Math.max(1, Math.ceil(filteredWarnings.length / pageSize)));
  const safePage = $derived(Math.min(currentPage, totalPages));
  const startIndex = $derived((safePage - 1) * pageSize);
  const pageNumbers = $derived(buildPageNumbers(safePage, totalPages));

  const visibleWarnings = $derived(
    filteredWarnings.slice(startIndex, startIndex + pageSize).map((warning) => ({
      warning,
      current:
        activeAreaNorm !== "" &&
        normalizeSeaAreaName(warning.sea_area_name) === activeAreaNorm,
    })),
  );

  function handleSearchInput() {
    currentPage = 1;
  }

  function clearSearch() {
    searchQuery = "";
    currentPage = 1;
  }

  function goToPage(page: number) {
    currentPage = Math.max(1, Math.min(page, totalPages));
  }
</script>

<div class="weather-list">
  <div class="toolbar">
    <p class="meta">
      <span>{data.updatedAt} · Sumber {data.source}</span>
      {#if uniqueWarnings.length > 0}
        <Badge tone="neutral">{uniqueWarnings.length} perairan</Badge>
      {/if}
      {#if old}
        <Badge tone="danger">Data lama</Badge>
      {/if}
    </p>

    {#if data.fetched_at !== null && uniqueWarnings.length > 0}
      <div class="search-box">
        <DashboardIcon name="search" size={15} class="search-icon" />
        <input
          type="search"
          bind:value={searchQuery}
          oninput={handleSearchInput}
          placeholder="Cari perairan (mis. Sabang, Aceh)..."
          aria-label="Cari nama perairan"
        />
        {#if trimmedQuery}
          <button
            type="button"
            class="clear-btn"
            aria-label="Hapus pencarian"
            onclick={clearSearch}
          >
            <DashboardIcon name="close" size={14} />
          </button>
        {/if}
      </div>
    {/if}
  </div>

  {#if data.fetched_at === null}
    <p class="empty">
      Belum ada snapshot BMKG yang tersimpan. Data muncul setelah polling pertama berhasil.
    </p>
  {:else if uniqueWarnings.length === 0}
    <p class="empty">Tidak ada peringatan gelombang menurut data snapshot ini.</p>
  {:else if filteredWarnings.length === 0}
    <div class="empty empty-search" role="status">
      <p>Tidak ada perairan yang cocok dengan "{trimmedQuery}".</p>
      <Button size="sm" variant="secondary" onclick={clearSearch}>Reset pencarian</Button>
    </div>
  {:else}
    <div class="table-shell">
      <!-- Tampilan tabel rapi untuk layar web / tablet -->
      <div class="desktop-table">
        <table>
          <caption class="sr-only">Peringatan gelombang per Perairan</caption>
          <thead>
            <tr>
              <th scope="col">Perairan</th>
              <th scope="col">Kategori</th>
              <th scope="col" class="num">Gelombang</th>
            </tr>
          </thead>
          <tbody>
            {#each visibleWarnings as { warning, current } (warning.sea_area_name)}
              <tr class={{ current }}>
                <th scope="row">
                  <div class="area-cell">
                    <span>{warning.sea_area_name}</span>
                    {#if current}
                      <Badge tone="info">Aktif</Badge>
                    {/if}
                  </div>
                </th>
                <td>
                  <Badge tone={warningTone(warning.category)} glyph="wave">
                    {warningLabel(warning.category)}
                  </Badge>
                </td>
                <td class="num">{formatWaveMax(warning.wave_max_m)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      <!-- Tampilan kartu ringkas untuk layar mobile agar tidak perlu scroll horizontal -->
      <ul class="mobile-cards" aria-label="Peringatan gelombang per Perairan">
        {#each visibleWarnings as { warning, current } (warning.sea_area_name)}
          <li class={["mobile-card", { current }]}>
            <div class="area-cell">
              <span class="mobile-area">{warning.sea_area_name}</span>
              {#if current}
                <Badge tone="info">Aktif</Badge>
              {/if}
            </div>
            <div class="mobile-meta">
              <Badge tone={warningTone(warning.category)} glyph="wave">
                {warningLabel(warning.category)}
              </Badge>
              <span class="mobile-wave">{formatWaveMax(warning.wave_max_m)}</span>
            </div>
          </li>
        {/each}
      </ul>

      {#if totalPages > 1}
        <div class="table-footer">
          <nav class="pagination" aria-label="Navigasi halaman peringatan cuaca">
            <button
              type="button"
              class="page-btn nav-btn"
              disabled={safePage <= 1}
              onclick={() => goToPage(safePage - 1)}
            >
              Sebelumnya
            </button>

            <div class="page-numbers">
              {#each pageNumbers as page, idx (`${page ?? "gap"}-${idx}`)}
                {#if page === null}
                  <span class="page-ellipsis" aria-hidden="true">…</span>
                {:else}
                  <button
                    type="button"
                    class={["page-btn", { active: page === safePage }]}
                    aria-current={page === safePage ? "page" : undefined}
                    onclick={() => goToPage(page)}
                  >
                    {page}
                  </button>
                {/if}
              {/each}
            </div>

            <span class="mobile-page-indicator" aria-live="polite">
              {safePage} / {totalPages}
            </span>

            <button
              type="button"
              class="page-btn nav-btn"
              disabled={safePage >= totalPages}
              onclick={() => goToPage(safePage + 1)}
            >
              Berikutnya
            </button>
          </nav>
        </div>
      {/if}
    </div>
  {/if}

  <p class="note">
    Informasi BMKG adalah bahan evaluasi. Keputusan berlayar ada pada KSOP/Syahbandar dan nakhoda.
  </p>
</div>

<style>
  .weather-list {
    display: grid;
    gap: 14px;
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    color: var(--ss-muted);
    font-size: 13px;
  }

  .search-box {
    position: relative;
    display: flex;
    align-items: center;
    flex: 1 1 240px;
    max-width: 320px;
  }

  .search-box :global(.search-icon) {
    position: absolute;
    left: 12px;
    color: var(--ss-muted);
    pointer-events: none;
  }

  .search-box input {
    width: 100%;
    height: 38px;
    padding: 0 34px 0 36px;
    border: 1px solid var(--ss-line);
    border-radius: var(--ss-radius-control);
    background: var(--ss-surface);
    color: var(--ss-coastal);
    font-size: 13px;
    transition: border-color var(--ss-motion), box-shadow var(--ss-motion);
  }

  .search-box input::placeholder {
    color: var(--ss-muted);
    opacity: 0.8;
  }

  .search-box input:focus {
    outline: none;
    border-color: var(--ss-ocean);
    box-shadow: 0 0 0 3px #176b731f;
  }

  .search-box input::-webkit-search-cancel-button {
    -webkit-appearance: none;
    appearance: none;
  }

  .clear-btn {
    position: absolute;
    right: 6px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--ss-muted);
    cursor: pointer;
    transition: background-color var(--ss-motion), color var(--ss-motion);
  }

  .clear-btn:hover {
    background: var(--ss-warm);
    color: var(--ss-coastal);
  }

  .empty {
    padding: 18px;
    border: 1px dashed var(--ss-line);
    border-radius: 14px;
    background: var(--ss-warm);
    font-size: 14px;
    color: var(--ss-muted);
  }

  .empty-search {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .table-shell {
    overflow: hidden;
    border: 1px solid var(--ss-line);
    border-radius: 14px;
    background: var(--ss-surface);
  }

  .desktop-table {
    overflow-x: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  th,
  td {
    padding: 11px 16px;
    text-align: left;
    border-bottom: 1px solid var(--ss-line);
    vertical-align: middle;
  }

  .num {
    text-align: right;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
    font-weight: 600;
  }

  thead th {
    font-size: 12px;
    font-weight: 600;
    color: var(--ss-muted);
    background: var(--ss-warm);
  }

  tbody tr {
    transition: background-color var(--ss-motion);
  }

  tbody tr:hover {
    background: #faf9f499;
  }

  tbody tr:last-child > * {
    border-bottom: 0;
  }

  tbody th {
    font-weight: 600;
    color: var(--ss-coastal);
  }

  .area-cell {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  tr.current,
  .mobile-card.current {
    background: #d5e9e355;
  }

  tr.current:hover {
    background: #d5e9e380;
  }

  .mobile-cards {
    display: none;
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .mobile-card {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-bottom: 1px solid var(--ss-line);
  }

  .mobile-card:last-child {
    border-bottom: 0;
  }

  .mobile-area {
    font-size: 14px;
    font-weight: 600;
    color: var(--ss-coastal);
  }

  .mobile-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .mobile-wave {
    font-size: 13px;
    font-weight: 600;
    color: var(--ss-coastal);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .table-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding: 12px 16px;
    border-top: 1px solid var(--ss-line);
    background: var(--ss-warm);
  }

  .pagination {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .page-numbers {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .mobile-page-indicator {
    display: none;
    font-size: 12px;
    font-weight: 600;
    color: var(--ss-coastal);
    font-variant-numeric: tabular-nums;
    padding: 0 6px;
  }

  .page-btn {
    min-width: 32px;
    height: 32px;
    padding: 0 10px;
    border: 1px solid var(--ss-line);
    border-radius: 9px;
    background: var(--ss-surface);
    color: var(--ss-coastal);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: background-color var(--ss-motion), border-color var(--ss-motion), color var(--ss-motion);
  }

  .page-btn:hover:not(:disabled) {
    border-color: var(--ss-ocean);
    color: var(--ss-ocean);
  }

  .page-btn.active {
    border-color: var(--ss-ocean);
    background: var(--ss-ocean);
    color: #ffffff;
  }

  .page-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .page-ellipsis {
    padding: 0 4px;
    font-size: 12px;
    color: var(--ss-muted);
  }

  .note {
    font-size: 13px;
    color: var(--ss-muted);
  }

  @media (max-width: 640px) {
    .search-box {
      max-width: none;
    }

    .desktop-table {
      display: none;
    }

    .mobile-cards {
      display: block;
    }

    .table-footer {
      justify-content: stretch;
      padding: 12px 14px;
    }

    .pagination {
      justify-content: space-between;
      width: 100%;
    }

    .page-numbers {
      display: none;
    }

    .mobile-page-indicator {
      display: inline-block;
    }

    .nav-btn {
      flex: 1 1 auto;
      height: 36px;
    }
  }
</style>
