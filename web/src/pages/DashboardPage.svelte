<script lang="ts">
  import DashboardLayout from "../components/layout/DashboardLayout.svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import WeatherMonitorCard from "../components/dashboard/WeatherMonitorCard.svelte";
  import MetricSummaryRow from "../components/dashboard/MetricSummaryRow.svelte";
  import RecentCasesCard from "../components/dashboard/RecentCasesCard.svelte";
  import AgentActivityCard from "../components/dashboard/AgentActivityCard.svelte";
  import Button from "../components/ui/Button.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import Card from "../components/ui/Card.svelte";
  import {
    AGENT_ACTIVITIES,
    DASHBOARD_METRICS,
    RECENT_CASES,
    WEATHER_SNAPSHOT,
    type CaseItem,
  } from "../components/dashboard/dashboardData";
  import type { AuthSession, UserRole } from "../lib/api/auth";
  import { activeRoute, dashboard, home, navigation, routes, settings, follow } from "../lib/config/navigation";
  import { dashboardTrips } from "../lib/mocks/dashboardTrips";

  let { path, onNavigate, session = null, onLogout }: {
    path: string;
    onNavigate: (path: string) => void;
    session?: AuthSession | null;
    onLogout?: () => void;
  } = $props();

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
  const caseItem = $derived(RECENT_CASES.find(item => path === routes["pusat-ai"] + "/" + item.id));
  const trip = $derived(dashboardTrips.find(item => path === routes["daftar-trip"] + "/" + item.id));
  const parent = $derived(caseItem || trip ? routes[active] : home);
  const quickLinks = [
    { label: "Lihat daftar Trip", path: routes["daftar-trip"] },
    { label: "Cek cuaca & maklumat", path: routes["cuaca-maklumat"] },
    { label: "Buka Outbox", path: routes.outbox },
  ];
  const metricRoutes: Record<string, string> = {
    "trip-mendatang": routes["daftar-trip"],
    "trip-terdampak": routes["pusat-ai"],
    "peserta-terdampak": routes["daftar-peserta"],
    "perlu-keputusan": routes.persetujuan,
  };
  let notice = $state("");

  function selectCase(item: CaseItem) {
    go(routes["pusat-ai"] + "/" + item.id);
  }

  function go(target: string) {
    notice = "";
    onNavigate(target);
  }

</script>

<svelte:head>
  <title>{caseItem?.title ?? trip?.name ?? title} — Seashift</title>
</svelte:head>

<DashboardLayout {session} {active} {title} {groups} {role} {onLogout}
  onRole={(next) => (demoRole = next)} onNavigate={go}>
  {#if path === home}
    <div class="grid grid-cols-1 gap-5">
      <div class="flex flex-wrap items-center justify-between gap-4">
        <div class="min-w-0">
          <h1 class="text-[clamp(24px,2.15vw,34px)] font-bold tracking-tight wrap-anywhere">
            Selamat pagi, <span class="text-[var(--ss-ocean)]">{displayName}!</span>
          </h1>
          <p class="mt-1 text-[13px] text-[var(--ss-muted)]">{operatorName} · Senin, 21 Desember 2026</p>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button variant="secondary" popovertarget="quick-links">
            <DashboardIcon name="plus" size={17} />Tindakan cepat
          </Button>
          <div id="quick-links" popover="auto">
            {#each quickLinks as link (link.path)}
              <a href={link.path} onclick={(event) => follow(event, go)}>{link.label}</a>
            {/each}
          </div>
          <Button onclick={() => (notice = "Simulasi Badai akan tersedia pada tahap interaksi dashboard.")}>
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

      <WeatherMonitorCard weather={WEATHER_SNAPSHOT} onOpenDetail={() => go(routes["cuaca-maklumat"])} />
      <MetricSummaryRow metrics={DASHBOARD_METRICS} onSelectMetric={(id) => go(metricRoutes[id])} />
      <div class="grid grid-cols-1 gap-5 lg:grid-cols-12">
        <div class="lg:col-span-7">
          <RecentCasesCard cases={RECENT_CASES} onSelectCase={selectCase} onViewAll={() => go(routes["pusat-ai"])} />
        </div>
        <div class="lg:col-span-5">
          <AgentActivityCard activities={AGENT_ACTIVITIES} onViewHistory={() => go(routes["pusat-ai"])} />
        </div>
      </div>
      <footer class="flex justify-between text-xs text-[var(--ss-muted)]">
        <span>Seashift · Mode Simulasi</span>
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
      <h1 class="text-2xl font-bold">{caseItem?.title ?? trip?.name ?? title}</h1>

      {#if caseItem}
        <Card>
          <Badge tone={caseItem.statusTone}>{caseItem.statusLabel}</Badge>
          <p class="mt-4">{caseItem.id} · {caseItem.tripCount} Trip · {caseItem.dateLabel}</p>
        </Card>
      {:else if trip}
        <Card>{trip.id} · {trip.vessel} · {trip.date} WIB</Card>
      {:else if !active || path !== routes[active]}
        <Card>Halaman atau data simulasi ini tidak ditemukan.</Card>
      {:else if active === "pusat-ai" || active === "persetujuan"}
        <Card class="divide-y divide-[var(--ss-line)]">
          {#each RECENT_CASES.filter(item => active === "pusat-ai" || item.statusLabel === "Menunggu persetujuan") as item (item.id)}
            <button class="flex w-full cursor-pointer flex-wrap items-center justify-between gap-3 py-4 text-left"
              onclick={() => selectCase(item)}>
              <span class="font-semibold">{item.title}<small class="block font-normal">{item.id} · {item.tripCount} Trip</small></span>
              <Badge tone={item.statusTone}>{item.statusLabel}</Badge>
            </button>
          {/each}
        </Card>
        {#if active === "pusat-ai"}
          <Card>
            <h2 class="font-semibold">Riwayat aktivitas agen</h2>
            <ol class="mt-3 grid gap-3 text-sm">
              {#each AGENT_ACTIVITIES as activity (activity.id)}
                <li>
                  <strong>{activity.time} · {activity.title}</strong>
                  <p>{activity.detail}</p>
                </li>
              {/each}
            </ol>
          </Card>
        {/if}
      {:else if active === "daftar-trip" || active === "jadwal"}
        <Card class="divide-y divide-[var(--ss-line)]">
          {#each dashboardTrips as item (item.id)}
            <a href={routes["daftar-trip"] + "/" + item.id} onclick={(event) => follow(event, go)}
              class="flex flex-wrap justify-between gap-2 py-4">
              <span class="font-semibold">{item.name}<small class="block font-normal">{item.vessel}</small></span>
              <span>{item.date} WIB</span>
            </a>
          {/each}
        </Card>
      {:else if active === "cuaca-maklumat"}
        <Card>
          <Badge tone="warning">{WEATHER_SNAPSHOT.statusLabel}</Badge>
          <h2 class="mt-3 font-semibold">{WEATHER_SNAPSHOT.seaArea}</h2>
          <p class="my-2">Tinggi gelombang {WEATHER_SNAPSHOT.waveHeight} · Angin {WEATHER_SNAPSHOT.windSpeed}</p>
          <p class="text-sm text-[var(--ss-muted)]">{WEATHER_SNAPSHOT.source} · {WEATHER_SNAPSHOT.updatedAt}</p>
          <p class="mt-4 text-sm">Data simulasi untuk evaluasi trip. Keputusan pelayaran ada pada otoritas berwenang.</p>
        </Card>
      {:else if active === "pengaturan"}
        <Card>
          <h2 class="font-semibold">{operatorName}</h2>
          <p class="mt-2">{role === "owner" ? "Owner" : "Admin Ops"} · {session?.user.email ?? "Profil simulasi"}</p>
        </Card>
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
