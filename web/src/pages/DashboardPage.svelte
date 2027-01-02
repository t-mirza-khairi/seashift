<script lang="ts">
  import DashboardLayout from "../components/layout/DashboardLayout.svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import Overview from "../components/dashboard-v4/Overview.svelte";
  import StormSimulationDialog from "../components/dashboard-v4/StormSimulationDialog.svelte";
  import CaseListPage from "./cases/CaseListPage.svelte";
  import CaseDetailPage from "./cases/CaseDetailPage.svelte";
  import ApprovalPage from "./ApprovalPage.svelte";
  import WeatherNoticePage from "./WeatherNoticePage.svelte";
  import SettingsPage from "./SettingsPage.svelte";
  import ProfilePage from "./ProfilePage.svelte";
  import OutboxPage from "./OutboxPage.svelte";
  import RefundPage from "./RefundPage.svelte";
  import VoucherPage from "./VoucherPage.svelte";
  import VesselsPage from "./master/VesselsPage.svelte";
  import DestinationsPage from "./master/DestinationsPage.svelte";
  import RoutesPage from "./master/RoutesPage.svelte";
  import TripsPage from "./master/TripsPage.svelte";
  import ParticipantsPage from "./master/ParticipantsPage.svelte";
  import { TRIP_STATUS_LABELS } from "../lib/api/master";
  import { countPendingApprovals } from "../lib/approval";
  import { caseIdFromPath } from "../lib/caseLabels";
  import Button from "../components/ui/Button.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import Card from "../components/ui/Card.svelte";
  import type { Snippet } from "svelte";
  import type { AuthSession, UserRole } from "../lib/api/auth";
  import { activeRoute, dashboard, home, navigation, profile, routes, settings, follow } from "../lib/config/navigation";
  import { createWeatherResource } from "../lib/stores/weather.svelte";
  import { createDashboardResource } from "../lib/stores/dashboard.svelte";
  import type { OverviewData, WeatherCardData } from "../lib/types/dashboard";

  let {
    path,
    onNavigate,
    session,
    onLogout,
    demoBar,
  }: {
    path: string;
    onNavigate: (path: string) => void;
    session: AuthSession;
    onLogout?: () => void;
    demoBar?: Snippet;
  } = $props();

  const live = true;
  const liveWeather = createWeatherResource();
  const dashboardStore = createDashboardResource();

  function refreshAll() {
    if (!live) return;
    void liveWeather.load();
    void dashboardStore.load();
  }

  $effect(() => {
    if (!live) return;
    const controller = new AbortController();
    void liveWeather.load();
    void dashboardStore.load(controller.signal);
    return () => controller.abort();
  });

  // Koneksi SSE hanya hidup selama halaman Dashboard terbuka.
  const activityCaseId = $derived(path === home ? dashboardStore.latestCaseId : null);
  $effect(() => {
    if (activityCaseId) return dashboardStore.watchActivities(activityCaseId);
  });

  // Sapaan dan tanggal mengikuti waktu WIB saat ini.
  function wibGreeting(now: Date): string {
    const hour = Number(
      new Intl.DateTimeFormat("en-GB", {
        timeZone: "Asia/Jakarta",
        hour: "2-digit",
        hour12: false,
      }).format(now),
    );
    if (hour >= 4 && hour < 11) return "Selamat pagi";
    if (hour >= 11 && hour < 15) return "Selamat siang";
    if (hour >= 15 && hour < 18) return "Selamat sore";
    return "Selamat malam";
  }

  const now = new Date();
  const greeting = wibGreeting(now);
  const todayLabel = new Intl.DateTimeFormat("id-ID", {
    timeZone: "Asia/Jakarta",
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
  }).format(now);

  const role = $derived<UserRole>(session.user.role);
  const operatorName = $derived(session.operator.name);
  const displayName = $derived(
    session.user.display_name?.trim() || session.user.email.split("@")[0] || "Pengguna",
  );

  const weatherSlides = $derived(dashboardStore.buildWeatherSlides(liveWeather.raw));
  const tripRows = $derived(dashboardStore.buildTripRows(liveWeather.raw));
  const caseRows = $derived(dashboardStore.buildCaseRows());
  const seaAreaOptions = $derived(dashboardStore.buildSeaAreaOptions(liveWeather.raw));
  const searchEntries = $derived(dashboardStore.buildSearchEntries(liveWeather.raw));
  const notifications = $derived(dashboardStore.buildNotifications(liveWeather.raw));

  const emptyWeather: WeatherCardData = {
    seaArea: "Pemantauan Cuaca BMKG",
    statusLabel: "Belum ada data BMKG",
    statusTone: "normal",
    waveHeight: "—",
    windSpeed: null,
    updatedAt: "Menunggu data",
    source: "BMKG",
    fetched_at: null,
    stale: true,
    warnings: [],
  };

  const overviewData = $derived<OverviewData>({
    trips: tripRows,
    cases: caseRows,
    activities: dashboardStore.activities,
    activityState: dashboardStore.activityState,
    weather: weatherSlides[0] ?? liveWeather.data ?? emptyWeather,
  });

  const pendingApprovals = $derived(
    countPendingApprovals(caseRows, role, dashboardStore.completeDraftIds),
  );

  const groups = $derived(
    navigation(role, {
      cases: caseRows.length,
      approvals: pendingApprovals,
    }),
  );
  const active = $derived(activeRoute(path));
  const pages = $derived([
    dashboard,
    ...groups.flatMap(group => group.items.flatMap(item => item.children ?? [item])),
    settings,
    profile,
  ]);
  const title = $derived(pages.find(item => item.id === active)?.label ?? "Halaman tidak ditemukan");
  const caseId = $derived(caseIdFromPath(path));
  const selectedTrip = $derived(
    dashboardStore.buildTripRows(liveWeather.raw, true).find(item => path === routes["daftar-trip"] + "/" + item.id),
  );
  const selectedTripStatus = $derived(dashboardStore.trips.find(item => item.id === selectedTrip?.id)?.status ?? "scheduled");
  const parent = $derived(caseId || selectedTrip ? routes[active] : home);
  const quickLinks = [
    { label: "Lihat daftar Trip", path: routes["daftar-trip"] },
    { label: "Cek cuaca & maklumat", path: routes["cuaca-maklumat"] },
    { label: "Buka Outbox", path: routes.outbox },
  ];
  let notice = $state("");
  let stormOpen = $state(false);
  let approvalCaseId = $state<string | null>(null);
  let selectedParticipantTripId = $state<string | null>(null);

  const weatherPage = $derived<WeatherCardData | null>(weatherSlides[0] ?? liveWeather.data);

  function stormStarted({ caseId: nextCaseId }: { caseId: string }) {
    dashboardStore.recordOpenedCase(nextCaseId, "storm_simulation");
    void dashboardStore.load();
    go(routes["pusat-ai"] + "/" + nextCaseId);
  }

  function handleOpenCaseFromNotice(nextCaseId: string) {
    dashboardStore.recordOpenedCase(nextCaseId, "sailing_notice");
    void dashboardStore.load();
    openApproval(nextCaseId);
  }

  function openApproval(nextCaseId: string) {
    approvalCaseId = nextCaseId;
    go(routes.persetujuan);
  }

  function handleOpenParticipants(tripId: string) {
    selectedParticipantTripId = tripId;
    go(routes["daftar-peserta"]);
  }

  function go(target: string) {
    notice = "";
    if (target !== routes.persetujuan) {
      approvalCaseId = null;
    }
    if (target !== routes["daftar-peserta"]) {
      selectedParticipantTripId = null;
    }
    onNavigate(target);
  }
</script>

<svelte:head>
  <title>{caseId ? "Kasus" : selectedTrip?.name ?? title} — Seashift</title>
</svelte:head>

<DashboardLayout
  {session}
  {active}
  {title}
  {groups}
  {role}
  {searchEntries}
  {notifications}
  {onLogout}
  {demoBar}
  onNavigate={go}
>
  <!-- Di dalam layout agar token warna .ss-dashboard berlaku untuk dialog. -->
  <StormSimulationDialog
    open={stormOpen}
    authenticated={live}
    seaAreas={seaAreaOptions}
    onClose={() => (stormOpen = false)}
    onStarted={stormStarted}
  />

  {#if path === home}
    <div class="grid grid-cols-1 gap-5">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div class="min-w-0">
          <h1 class="text-[clamp(24px,2.15vw,34px)] font-bold tracking-tight wrap-anywhere">
            {greeting}, <span class="text-[var(--ss-ocean)]">{displayName}</span>
          </h1>
          <p class="mt-1 text-[13px] text-[var(--ss-muted)]">{operatorName} · {todayLabel}</p>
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
          <Button onclick={() => (stormOpen = true)} disabled={!live}>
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

      {#if !live}
        <Card class="text-center">
          <p class="text-sm text-[var(--ss-muted)]">
            Masuk dengan akun Operator untuk memuat data cuaca BMKG dan operasional Trip secara langsung.
          </p>
          <Button class="mt-3" onclick={() => go("/masuk")}>Masuk sekarang</Button>
        </Card>
      {:else}
        <Overview
          data={overviewData}
          {role}
          {pendingApprovals}
          loadState={dashboardStore.state}
          loadError={dashboardStore.error}
          onRetry={refreshAll}
          onNavigate={go}
          {weatherSlides}
          weatherState={liveWeather.state}
          weatherError={liveWeather.error}
          onWeatherRetry={() => liveWeather.load()}
        />
      {/if}

      <footer class="flex flex-wrap justify-between gap-2 text-xs text-[var(--ss-muted)]">
        <span>Seashift · Data operasional & BMKG · Waktu dalam WIB</span>
        <a href="/" onclick={(event) => follow(event, go)}>Kembali ke beranda</a>
      </footer>
    </div>
  {:else}
    <div class="grid grid-cols-1 gap-5">
      {#if active !== "cuaca-maklumat"}
        <a class="inline-flex min-h-[44px] w-fit items-center gap-2 rounded-lg pr-3 text-sm font-semibold text-[var(--ss-ocean)] hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--ss-ocean)]"
          href={parent} onclick={(event) => follow(event, go)}>
          <DashboardIcon name="chevron-right" class="rotate-180" size={15} />
          Kembali ke {parent === home ? "Dashboard" : title}
        </a>
        {#if !caseId}
          <h1 class="text-2xl font-bold">{selectedTrip?.name ?? title}</h1>
        {/if}
      {/if}

      {#if caseId}
        {#key caseId}
          <CaseDetailPage {caseId} {role} onNavigate={go} onOpenApproval={openApproval} />
        {/key}
      {:else if selectedTrip}
        <Card>
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div>
              <p class="font-semibold">{selectedTrip.name}</p>
              <p class="mt-1 text-sm text-[var(--ss-muted)]">
                {selectedTrip.vessel} · {selectedTrip.date} · {selectedTrip.passengers} peserta
              </p>
            </div>
            <Badge tone={selectedTrip.affected ? "danger" : "info"}>
              {selectedTrip.affected ? "Terdampak" : TRIP_STATUS_LABELS[selectedTripStatus]}
            </Badge>
          </div>
          <div class="mt-4 flex flex-wrap gap-2">
            <Button variant="secondary" size="sm" onclick={() => handleOpenParticipants(selectedTrip.id)}>
              Lihat daftar peserta
            </Button>
            <Button variant="ghost" size="sm" onclick={() => go(routes["daftar-trip"])}>
              Kelola di Daftar Trip
            </Button>
          </div>
        </Card>
      {:else if !active || path !== routes[active]}
        <Card>Halaman tidak ditemukan.</Card>
      {:else if active === "pusat-ai"}
        <CaseListPage filter="all" extraCases={caseRows} onNavigate={go} />
      {:else if active === "persetujuan"}
        <ApprovalPage
          {session}
          {role}
          initialCaseId={approvalCaseId}
          onChanged={() => void dashboardStore.load()}
        />
      {:else if active === "kapal"}
        <VesselsPage {live} onNavigate={go} />
      {:else if active === "destinasi"}
        <DestinationsPage {live} onNavigate={go} />
      {:else if active === "rute"}
        <RoutesPage {live} onNavigate={go} />
      {:else if active === "daftar-trip" || active === "jadwal"}
        <TripsPage
          {live}
          onNavigate={go}
          onOpenParticipants={handleOpenParticipants}
          onChanged={() => void dashboardStore.load()}
        />
      {:else if active === "daftar-peserta"}
        <ParticipantsPage {live} initialTripId={selectedParticipantTripId} onNavigate={go} />
      {:else if active === "cuaca-maklumat"}
        <WeatherNoticePage
          {live}
          {session}
          {weatherPage}
          weatherState={liveWeather.state}
          weatherError={liveWeather.error}
          onReloadWeather={() => liveWeather.load()}
          onOpenCase={handleOpenCaseFromNotice}
        />
      {:else if active === "profil"}
        <ProfilePage {session} {onLogout} onNavigate={go} />
      {:else if active === "pengaturan"}
        <SettingsPage {session} {role} />
      {:else if active === "outbox"}
        <OutboxPage {live} onNavigate={go} />
      {:else if active === "kewajiban-refund"}
        <RefundPage {live} {role} onNavigate={go} />
      {:else if active === "voucher"}
        <VoucherPage {live} onNavigate={go} />
      {:else}
        <Card>
          <Badge tone="info">Segera tersedia</Badge>
          <p class="mt-3 text-sm text-[var(--ss-muted)]">Halaman {title} belum memiliki endpoint backend.</p>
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
