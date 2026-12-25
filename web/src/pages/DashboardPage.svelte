<script lang="ts">
  import DashboardLayout from "../components/layout/DashboardLayout.svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import Overview from "../components/dashboard-v4/Overview.svelte";
  import WeatherWarningList from "../components/dashboard-v4/WeatherWarningList.svelte";
  import StormSimulationDialog from "../components/dashboard-v4/StormSimulationDialog.svelte";
  import CaseListPage from "./cases/CaseListPage.svelte";
  import CaseDetailPage from "./cases/CaseDetailPage.svelte";
  import ApprovalPage from "./ApprovalPage.svelte";
  import SailingNoticePage from "./SailingNoticePage.svelte";
  import SettingsPage from "./SettingsPage.svelte";
  import { findDemoCase } from "../lib/mocks/cases";
  import { caseIdFromPath, triggerKindLabel } from "../lib/caseLabels";
  import { dashboardDemo } from "../lib/mocks/dashboardOverview";
  import Button from "../components/ui/Button.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import Card from "../components/ui/Card.svelte";
  import type { AuthSession, UserRole } from "../lib/api/auth";
  import { activeRoute, dashboard, home, navigation, routes, settings, follow } from "../lib/config/navigation";
  import { createWeatherResource } from "../lib/stores/weather.svelte";

  const { cases, trips, activities, weather } = dashboardDemo;
  // Pratinjau kondisi data hanya tersedia di server pengembangan.
  const preview = import.meta.env.DEV ? new URLSearchParams(location.search).get("preview") : null;
  const loadState = preview === "empty" || preview === "loading" || preview === "error" ? preview : "ready";
  const clock = new Intl.DateTimeFormat("id-ID", { timeZone: "Asia/Jakarta", hour: "2-digit", minute: "2-digit" });

  let { path, onNavigate, session = null, onLogout }: {
    path: string;
    onNavigate: (path: string) => void;
    session?: AuthSession | null;
    onLogout?: () => void;
  } = $props();

  // Mode live bila ada sesi Operator; tanpa sesi tetap memakai data simulasi berlabel.
  const live = $derived(session !== null);
  const liveWeather = createWeatherResource();
  $effect(() => {
    if (live) liveWeather.load();
  });
  const weatherPage = $derived(live && liveWeather.data ? liveWeather.data : weather);

  let demoRole = $state<UserRole>("owner");
  const role = $derived(session?.user.role ?? demoRole);
  const operatorName = $derived(session?.operator.name ?? "Sabang Explorer");
  const displayName = $derived(session?.user.email.split("@")[0] ?? "Mirza");
  const groups = $derived(navigation(role));
  const active = $derived(activeRoute(path));
  const pages = $derived([
    dashboard,
    ...groups.flatMap(group => group.items.flatMap(item => item.children ?? [item])),
    settings,
  ]);
  const title = $derived(pages.find(item => item.id === active)?.label ?? "Halaman tidak ditemukan");
  // Segmen setelah /dashboard/kasus/. CaseDetailPage memutuskan demo, live (UUID) atau tidak ditemukan.
  const caseId = $derived(caseIdFromPath(path));
  const demoCase = $derived(caseId && !live ? findDemoCase(caseId) : undefined);
  const trip = $derived(trips.find(item => path === routes["daftar-trip"] + "/" + item.id));
  const parent = $derived(caseId || trip ? routes[active] : home);
  const quickLinks = [
    { label: "Lihat daftar Trip", path: routes["daftar-trip"] },
    { label: "Cek cuaca & maklumat", path: routes["cuaca-maklumat"] },
    { label: "Buka Outbox", path: routes.outbox },
  ];
  let notice = $state("");
  let stormOpen = $state(false);
  let approvalCaseId = $state<string | null>(null);

  function stormStarted({ caseId }: { caseId: string | null }) {
    // Mode demo tidak memanggil API; tampilkan Kasus contoh.
    go(routes["pusat-ai"] + "/" + (caseId ?? cases[0].id));
  }

  function handleOpenCaseFromNotice(nextCaseId: string) {
    approvalCaseId = nextCaseId;
    go(routes.persetujuan);
  }

  function go(target: string) {
    notice = "";
    if (target !== routes.persetujuan) {
      approvalCaseId = null;
    }
    onNavigate(target);
  }
</script>

<svelte:head>
  <title>{demoCase ? triggerKindLabel(demoCase.item.trigger_kind) : caseId ? "Kasus" : trip?.name ?? title} — Seashift</title>
</svelte:head>

<DashboardLayout {session} {active} {title} {groups} {role} {onLogout}
  onRole={(next) => (demoRole = next)} onNavigate={go}>
  <!-- Di dalam layout agar token warna .ss-dashboard berlaku untuk dialog. -->
  <StormSimulationDialog open={stormOpen} mode={live ? "live" : "demo"}
    onClose={() => (stormOpen = false)} onStarted={stormStarted} />
  {#if path === home}
    <div class="grid grid-cols-1 gap-5">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div class="min-w-0">
          <h1 class="text-[clamp(24px,2.15vw,34px)] font-bold tracking-tight wrap-anywhere">
            Selamat pagi, <span class="text-[var(--ss-ocean)]">{displayName}!</span>
          </h1>
          <p class="mt-1 text-[13px] text-[var(--ss-muted)]">{operatorName} · Senin, 21 Desember 2026</p>
        </div>
        <div class="flex flex-wrap gap-2 max-sm:w-full max-sm:[&>button]:flex-1 max-sm:[&>button]:px-2 max-sm:[&>button]:text-xs">
          <Button variant="secondary" popovertarget="quick-links">
            <DashboardIcon name="plus" size={17} />Tindakan cepat
          </Button>
          <div id="quick-links" popover="auto">
            {#each quickLinks as link (link.path)}
              <a href={link.path} onclick={(event) => follow(event, go)}>{link.label}</a>
            {/each}
          </div>
          <Button onclick={() => (stormOpen = true)}>
            <DashboardIcon name="storm" size={17} />Simulasi Badai
          </Button>
        </div>
      </div>

      {#if notice}
        <div role="status" class="flex items-center justify-between rounded-xl bg-white px-4 py-2 text-sm">
          {notice}
          <Button size="sm" variant="ghost" aria-label="Tutup pemberitahuan" onclick={() => (notice = "")}>
            <DashboardIcon name="close" />
          </Button>
        </div>
      {/if}

      {#if live}
        <Overview data={dashboardDemo} {role} {loadState} onNavigate={go}
          weather={liveWeather.data} weatherState={liveWeather.state} weatherError={liveWeather.error}
          onWeatherRetry={() => liveWeather.load()} />
      {:else}
        <Overview data={dashboardDemo} {role} {loadState} onNavigate={go} />
      {/if}
      <footer class="flex flex-wrap justify-between gap-2 text-xs text-[var(--ss-muted)]">
        <span>Seashift · {live ? "Cuaca dari BMKG, data lain masih simulasi" : "Simulasi"} · Waktu dalam WIB</span>
        <a href="/" onclick={(event) => follow(event, go)}>Kembali ke beranda</a>
      </footer>
    </div>
  {:else}
    <div class="grid grid-cols-1 gap-5">
      <a class="flex w-fit items-center gap-2 text-sm font-semibold text-[var(--ss-ocean)]"
        href={parent} onclick={(event) => follow(event, go)}>
        <DashboardIcon name="chevron-right" class="rotate-180" size={15} />
        Kembali ke {parent === home ? "Dashboard" : title}
      </a>
      {#if !caseId}
        <h1 class="text-2xl font-bold">{trip?.name ?? title}</h1>
      {/if}

      {#if caseId}
        {#key caseId}
          <CaseDetailPage {caseId} mode={live ? "live" : "demo"} onNavigate={go} />
        {/key}
      {:else if trip}
        <Card>{trip.id} · {trip.vessel} · {trip.date} WIB · {trip.passengers} peserta</Card>
      {:else if !active || path !== routes[active]}
        <Card>Halaman atau data simulasi ini tidak ditemukan.</Card>
      {:else if active === "pusat-ai"}
        <CaseListPage mode={live ? "live" : "demo"} filter="all" onNavigate={go} />
        {#if !live}
          <Card>
            <h2 class="font-semibold">Riwayat aktivitas agen</h2>
            <ol class="mt-3 grid gap-3 text-sm">
              {#each activities as activity (activity.seq)}
                <li>
                  <strong>{clock.format(new Date(activity.at))} · {activity.title}</strong>
                  <p>{activity.result_summary}</p>
                </li>
              {/each}
            </ol>
          </Card>
        {/if}
      {:else if active === "persetujuan"}
        <ApprovalPage {session} {role} initialCaseId={approvalCaseId} />
      {:else if active === "daftar-trip" || active === "jadwal"}
        <Card class="divide-y divide-[var(--ss-line)]">
          {#each trips as item (item.id)}
            <a href={routes["daftar-trip"] + "/" + item.id} onclick={(event) => follow(event, go)}
              class="flex flex-wrap justify-between gap-2 py-4">
              <span class="font-semibold">{item.name}<small class="block font-normal">{item.vessel}</small></span>
              <span>{item.date} WIB</span>
            </a>
          {/each}
        </Card>
      {:else if active === "cuaca-maklumat"}
        <Card>
          {#if live && liveWeather.data === null}
            <p role={liveWeather.state === "error" ? "alert" : "status"}>
              {liveWeather.state === "error" ? liveWeather.error : "Memuat data cuaca…"}
            </p>
            {#if liveWeather.state === "error"}
              <Button class="mt-3" variant="secondary" onclick={() => liveWeather.load()}>Coba lagi</Button>
            {/if}
          {:else}
            <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
              <h2 class="font-semibold">{weatherPage.seaArea}</h2>
              {#if !live}<Badge tone="info">Data simulasi</Badge>{/if}
            </div>
            <WeatherWarningList data={weatherPage} />
          {/if}
        </Card>
        <SailingNoticePage {session} onOpenCase={handleOpenCaseFromNotice} />
      {:else if active === "pengaturan"}
        <SettingsPage {session} {role} />
      {:else}
        <Card>
          <Badge tone="info">Pratinjau navigasi</Badge>
          <p class="mt-3">Halaman {title} sudah terhubung. Isi dan tindakan operasional menyusul pada fase berikutnya.</p>
        </Card>
      {/if}
    </div>
  {/if}
</DashboardLayout>

<style>
  #quick-links {
    margin: auto;
    padding: 6px;
    background: white;
    color: var(--ss-coastal);
    border: 1px solid var(--ss-line);
    border-radius: 14px;
    box-shadow: 0 12px 35px #123b4a24;
  }
  @supports (position-area: bottom span-right) {
    #quick-links {
      inset: auto;
      position-area: bottom span-right;
      margin: 6px 0 0;
      justify-self: start;
    }
  }
  #quick-links a {
    display: block;
    padding: 10px 14px;
    border-radius: 9px;
    font-size: 14px;
  }
  #quick-links a:hover, #quick-links a:focus-visible {
    background: var(--ss-mint);
  }
</style>
