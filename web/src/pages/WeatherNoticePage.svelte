<!--
  WeatherNoticePage.svelte
  Halaman Cuaca & Maklumat dengan tab terpisah antara pemantauan gelombang BMKG
  dan unggah Maklumat Pelayaran agar rapi di web maupun mobile.
-->
<script lang="ts">
  import Card from "../components/ui/Card.svelte";
  import Button from "../components/ui/Button.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import WeatherWarningList from "../components/dashboard-v4/WeatherWarningList.svelte";
  import SailingNoticePage from "./SailingNoticePage.svelte";
  import type { AuthSession } from "../lib/api/auth";
  import type { WeatherCardData } from "../lib/types/dashboard";
  import { dedupeWarningsByArea } from "../lib/mappers/weather";

  type ActiveTab = "cuaca" | "maklumat";

  let {
    live,
    session = null,
    weatherPage = null,
    weatherState,
    weatherError = null,
    onReloadWeather,
    onOpenCase,
  }: {
    live: boolean;
    session?: AuthSession | null;
    weatherPage: WeatherCardData | null;
    weatherState: "loading" | "ready" | "error";
    weatherError: string | null;
    onReloadWeather: () => void;
    onOpenCase: (caseId: string) => void;
  } = $props();

  let activeTab = $state<ActiveTab>("cuaca");

  const warningCount = $derived(
    weatherPage ? dedupeWarningsByArea(weatherPage.warnings, weatherPage.seaArea).length : 0,
  );
</script>

<div class="wn-page">
  <div class="tab-bar" role="tablist" aria-label="Pilih tampilan Cuaca atau Maklumat">
    <button
      type="button"
      role="tab"
      id="tab-cuaca"
      aria-selected={activeTab === "cuaca"}
      aria-controls="panel-cuaca"
      class={["tab-btn", { active: activeTab === "cuaca" }]}
      onclick={() => (activeTab = "cuaca")}
    >
      <DashboardIcon name="weather" size={16} />
      <span>Cuaca BMKG</span>
      {#if live && warningCount > 0}
        <Badge tone={activeTab === "cuaca" ? "info" : "neutral"}>{warningCount}</Badge>
      {/if}
    </button>

    <button
      type="button"
      role="tab"
      id="tab-maklumat"
      aria-selected={activeTab === "maklumat"}
      aria-controls="panel-maklumat"
      class={["tab-btn", { active: activeTab === "maklumat" }]}
      onclick={() => (activeTab = "maklumat")}
    >
      <DashboardIcon name="document" size={16} />
      <span>Maklumat Pelayaran</span>
    </button>
  </div>

  {#if activeTab === "cuaca"}
    <div id="panel-cuaca" role="tabpanel" aria-labelledby="tab-cuaca">
      <Card>
        {#if !live}
          <p class="text-sm text-[var(--ss-muted)]">
            Masuk untuk melihat data peringatan gelombang BMKG.
          </p>
        {:else if weatherPage === null}
          <p role={weatherState === "error" ? "alert" : "status"}>
            {weatherState === "error" ? weatherError : "Memuat data cuaca BMKG…"}
          </p>
          {#if weatherState === "error"}
            <Button class="mt-3" variant="secondary" onclick={onReloadWeather}>Coba lagi</Button>
          {/if}
        {:else}
          <div class="weather-header">
            <div>
              <p class="eyebrow">Pemantauan BMKG</p>
              <h2 class="area-title">{weatherPage.seaArea}</h2>
            </div>
            <Button size="sm" variant="secondary" onclick={onReloadWeather}>
              Muat ulang BMKG
            </Button>
          </div>
          <WeatherWarningList data={weatherPage} pageSize={10} />
        {/if}
      </Card>
    </div>
  {:else}
    <div id="panel-maklumat" role="tabpanel" aria-labelledby="tab-maklumat">
      <SailingNoticePage {session} {onOpenCase} />
    </div>
  {/if}
</div>

<style>
  .wn-page {
    display: grid;
    gap: 18px;
  }

  .tab-bar {
    display: inline-grid;
    grid-template-columns: repeat(2, auto);
    gap: 6px;
    padding: 5px;
    width: fit-content;
    border: 1px solid var(--ss-line);
    border-radius: 15px;
    background: var(--ss-surface);
    box-shadow: var(--ss-shadow-control);
  }

  .tab-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 40px;
    padding: 8px 16px;
    border: 0;
    border-radius: 11px;
    background: transparent;
    color: var(--ss-muted);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: background-color var(--ss-motion), color var(--ss-motion), box-shadow var(--ss-motion);
  }

  .tab-btn:hover:not(.active) {
    background: var(--ss-warm);
    color: var(--ss-coastal);
  }

  .tab-btn.active {
    background: var(--ss-ocean);
    color: #ffffff;
    box-shadow: 0 2px 6px #176b7333;
  }

  .tab-btn.active :global(.ss-badge) {
    background: #ffffff29;
    color: #ffffff;
  }

  .weather-header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding-bottom: 16px;
    margin-bottom: 16px;
    border-bottom: 1px solid var(--ss-line);
  }

  .eyebrow {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--ss-ocean);
  }

  .area-title {
    margin-top: 2px;
    font-size: 18px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--ss-coastal);
  }

  @media (max-width: 640px) {
    .tab-bar {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      width: 100%;
    }

    .tab-btn {
      padding: 8px 10px;
      font-size: 12.5px;
      gap: 6px;
    }

    .weather-header {
      flex-direction: column;
      align-items: stretch;
    }

    .weather-header :global(button) {
      width: 100%;
      justify-content: center;
    }
  }
</style>
