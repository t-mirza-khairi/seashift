<script lang="ts">
  import type { UserRole } from "../../lib/api/auth";
  import type { OverviewData, TripFilter, WeatherSlide } from "../../lib/types/dashboard";
  import { routes } from "../../lib/config/navigation";
  import Card from "../ui/Card.svelte";
  import Button from "../ui/Button.svelte";
  import WeatherCard from "./WeatherCard.svelte";
  import WeatherDetailDialog from "./WeatherDetailDialog.svelte";
  import StatisticsCards from "./StatisticsCards.svelte";
  import RecentCases from "./RecentCases.svelte";
  import AgentActivity from "./AgentActivity.svelte";
  import UpcomingTrips from "./UpcomingTrips.svelte";

  let {
    data,
    role,
    pendingApprovals,
    onNavigate,
    loadState = "ready",
    loadError = null,
    onRetry,
    weatherSlides = [],
    weatherState = "ready",
    weatherError = null,
    onWeatherRetry,
  }: {
    data: OverviewData;
    role: UserRole;
    pendingApprovals: number;
    onNavigate: (url: string) => void;
    loadState?: "ready" | "loading" | "empty" | "error";
    loadError?: string | null;
    onRetry?: () => void;
    weatherSlides?: WeatherSlide[];
    weatherState?: "loading" | "ready" | "error";
    weatherError?: string | null;
    onWeatherRetry?: () => void;
  } = $props();

  let weatherDetailOpen = $state(false);
  let detailSlide = $state<WeatherSlide | null>(null);

  let filter = $state<TripFilter>("Semua Trip");
  let list = $state<HTMLElement>();

  function selectMetric(id: string) {
    if (id === "trip-mendatang" || id === "trip-terdampak") {
      filter = id === "trip-mendatang" ? "Semua Trip" : "Terdampak";
      list?.focus({ preventScroll: true });
      list?.scrollIntoView({ block: "start" });
    } else {
      onNavigate(id === "peserta-terdampak" ? routes["daftar-peserta"] : routes.persetujuan);
    }
  }

  function openWeatherDetail(slide: WeatherSlide) {
    detailSlide = slide;
    weatherDetailOpen = true;
  }
</script>

<div class="overview">
  {#if loadState === "loading"}
    <div role="status" class="placeholder">
      <span class="sr-only">Memuat dashboard…</span>
      <div></div><div></div><div></div>
    </div>
  {:else if loadState === "error"}
    <Card class="text-center">
      <p role="alert">{loadError ?? "Dashboard gagal dimuat. Periksa koneksi lalu coba lagi."}</p>
      {#if onRetry}
        <Button class="mt-3" variant="secondary" onclick={onRetry}>Coba lagi</Button>
      {/if}
    </Card>
  {:else}
    <WeatherCard
      slides={weatherSlides}
      state={weatherState}
      error={weatherError}
      onRetry={onWeatherRetry}
      onDetail={openWeatherDetail}
    />
    {#if detailSlide}
      <WeatherDetailDialog
        data={detailSlide}
        open={weatherDetailOpen}
        onClose={() => (weatherDetailOpen = false)}
        onOpenPage={() => onNavigate(routes["cuaca-maklumat"])}
      />
    {/if}
    <StatisticsCards {data} {role} {pendingApprovals} onSelect={selectMetric} />
    <div class="panels">
      <RecentCases
        cases={data.cases}
        onSelect={item => onNavigate(routes["pusat-ai"] + "/" + item.id)}
        onAll={() => onNavigate(routes["pusat-ai"])}
      />
      <AgentActivity activities={data.activities} state={data.activityState} onHistory={() => onNavigate(routes["pusat-ai"])} />
    </div>
    <section bind:this={list} tabindex="-1" aria-label="Daftar trip">
      <UpcomingTrips trips={data.trips} bind:filter onSelect={id => onNavigate(routes["daftar-trip"] + "/" + id)} />
    </section>
  {/if}
</div>

<style>
  .overview { container-type: inline-size; display: grid; grid-template-columns: minmax(0,1fr); gap: 20px; }
  .panels { display: grid; grid-template-columns: minmax(0,1.48fr) minmax(0,1fr); gap: 20px; }
  section { scroll-margin-top: 86px; border-radius: 22px; }
  .overview :global(.overview-heading) { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .overview :global(.overview-heading h2) { display: flex; align-items: center; gap: 8px; font-size: 18px; font-weight: 700; letter-spacing: -.025em; }
  .overview :global(.overview-heading button) {
    display: flex; align-items: center; gap: 6px; min-height: 32px; color: var(--ss-ocean);
    cursor: pointer; font-size: 12px; font-weight: 600;
  }
  .overview :global(.overview-heading button:hover) { text-decoration: underline; }
  .overview :global(.overview-empty) { text-align: center; padding: 25px; color: var(--ss-muted); font-size: 13px; }
  .placeholder { display: grid; gap: 20px; }
  .placeholder div { background: linear-gradient(105deg,#e4efec,#f5f8f7,#e4efec); border-radius: 22px; height: 220px; }
  .placeholder div:nth-child(3) { height: 112px; }
  @container (max-width: 760px) {
    .panels { grid-template-columns: minmax(0,1fr); gap: 14px; }
    .overview :global(.overview-heading h2) { font-size: 16px; }
  }
  @media (max-width: 760px) { .overview { gap: 14px; } }
</style>
