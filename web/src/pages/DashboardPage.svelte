<!--
  DashboardPage.svelte
  Halaman utama Dashboard Operator Seashift dengan tampilan putih bersih,
  terstruktur, dan memisahkan setiap bagian ke komponen tersendiri.
-->
<script lang="ts">
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import DashboardSidebar from "../components/dashboard/DashboardSidebar.svelte";
  import DashboardTopbar from "../components/dashboard/DashboardTopbar.svelte";
  import WeatherMonitorCard from "../components/dashboard/WeatherMonitorCard.svelte";
  import MetricSummaryRow from "../components/dashboard/MetricSummaryRow.svelte";
  import RecentCasesCard from "../components/dashboard/RecentCasesCard.svelte";
  import AgentActivityCard from "../components/dashboard/AgentActivityCard.svelte";
  import SettingsPage from "./SettingsPage.svelte";
  import ApprovalPage from "./ApprovalPage.svelte";
  import SailingNoticePage from "./SailingNoticePage.svelte";
  import {
    AGENT_ACTIVITIES,
    DASHBOARD_METRICS,
    RECENT_CASES,
    WEATHER_SNAPSHOT,
    type CaseItem,
  } from "../components/dashboard/dashboardData";

  import type { AuthSession } from "../lib/api/auth";

  let {
    onNavigate,
    session = null,
    onLogout,
  }: {
    onNavigate?: (path: string) => void;
    session?: AuthSession | null;
    onLogout?: () => void;
  } = $props();

  const operatorName = $derived(session?.operator.name ?? "Sabang Explorer");
  const displayName = $derived(
    session?.user.email.split("@")[0] ?? "Mirza"
  );

  let activeNav = $state("dashboard");
  let activeCaseId = $state<string | null>(null);
  let sidebarCollapsed = $state(false);
  let mobileMenuOpen = $state(false);
  let searchQuery = $state("");
  let noticeMessage = $state<string | null>(null);

  const filteredCases = $derived.by(() => {
    const keyword = searchQuery.trim().toLowerCase();
    if (!keyword) return RECENT_CASES;

    return RECENT_CASES.filter(
      (item) =>
        item.title.toLowerCase().includes(keyword) ||
        item.id.toLowerCase().includes(keyword) ||
        item.statusLabel.toLowerCase().includes(keyword)
    );
  });

  function handleToggleSidebar() {
    if (window.innerWidth < 1024) {
      mobileMenuOpen = !mobileMenuOpen;
    } else {
      sidebarCollapsed = !sidebarCollapsed;
    }
  }

  function handleSelectNav(id: string) {
    const resolvedId = id === "perlu-keputusan" ? "persetujuan" : id;
    activeNav = resolvedId;
    if (resolvedId !== "persetujuan") {
      activeCaseId = null;
    }
    if (
      resolvedId === "dashboard" ||
      resolvedId === "pengaturan" ||
      resolvedId === "persetujuan" ||
      resolvedId === "cuaca-maklumat"
    ) {
      noticeMessage = null;
      return;
    }
    noticeMessage = `Menu "${resolvedId}" dipilih. Halaman lanjutan dapat dihubungkan di rute masing-masing.`;
  }

  function handleOpenCaseFromNotice(caseId: string) {
    activeCaseId = caseId;
    activeNav = "persetujuan";
    noticeMessage = null;
  }

  function handleSelectCase(_item: CaseItem) {
    activeNav = "persetujuan";
    noticeMessage = null;
  }

  function handleStormSimulation() {
    noticeMessage =
      "Simulasi Badai siap dijalankan untuk Perairan Sabang Banda Aceh.";
  }

  function handleQuickAction() {
    noticeMessage =
      "Pilih tindakan cepat: tambah Trip, unggah Maklumat Pelayaran, atau cek Outbox.";
  }
</script>

<div class="flex min-h-dvh bg-white text-[#0F172A]">
  <DashboardSidebar
    {activeNav}
    collapsed={sidebarCollapsed}
    mobileOpen={mobileMenuOpen}
    {onNavigate}
    onSelectNav={handleSelectNav}
    onCloseMobile={() => (mobileMenuOpen = false)}
  />

  <div class="flex min-w-0 flex-1 flex-col bg-white">
    <DashboardTopbar
      pageTitle={activeNav === "pengaturan"
        ? "Pengaturan"
        : activeNav === "persetujuan"
          ? "Persetujuan"
          : activeNav === "cuaca-maklumat"
            ? "Cuaca & Maklumat"
            : "Dashboard"}
      bind:searchQuery
      {session}
      onToggleSidebar={handleToggleSidebar}
      {onLogout}
    />

    <main class="flex-1 bg-white px-4 py-6 sm:px-6 lg:px-8">
      <div class="mx-auto max-w-[1200px] space-y-6">
        {#if activeNav === "pengaturan"}
          <SettingsPage {session} />
        {:else if activeNav === "persetujuan"}
          <ApprovalPage {session} initialCaseId={activeCaseId} />
        {:else if activeNav === "cuaca-maklumat"}
          <SailingNoticePage {session} onOpenCase={handleOpenCaseFromNotice} />
        {:else}
        <!-- Page Header -->
        <div
          class="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between"
        >
          <div>
            <h1
              class="text-2xl font-bold tracking-tight text-[#0F172A] sm:text-[26px]"
            >
              Selamat pagi, {displayName}
            </h1>
            <p class="mt-1 text-sm text-[#64748B]">
              {operatorName} · Senin, 21 Desember 2026
            </p>
          </div>

          <div class="flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              onclick={handleQuickAction}
              class="inline-flex items-center gap-1.5 rounded-lg border border-[#E5E7EB] bg-white px-3.5 py-2 text-sm font-medium text-[#0F172A] transition-colors hover:border-[#CBD5E1] hover:bg-[#F8FAFC]"
            >
              <DashboardIcon name="plus" size={16} class="text-[#475569]" />
              <span>Tindakan cepat</span>
            </button>

            <button
              type="button"
              onclick={handleStormSimulation}
              class="inline-flex items-center gap-2 rounded-lg bg-[#176B73] px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-[#12565D]"
            >
              <DashboardIcon name="storm" size={16} />
              <span>Simulasi Badai</span>
            </button>
          </div>
        </div>

        {#if noticeMessage}
          <div
            role="status"
            class="flex items-center justify-between gap-3 rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] px-4 py-3 text-xs text-[#334155]"
          >
            <span>{noticeMessage}</span>
            <button
              type="button"
              aria-label="Tutup pemberitahuan"
              onclick={() => (noticeMessage = null)}
              class="rounded p-1 text-[#64748B] hover:bg-white hover:text-[#0F172A]"
            >
              <DashboardIcon name="close" size={14} />
            </button>
          </div>
        {/if}

        <!-- Weather Monitoring Panel -->
        <WeatherMonitorCard
          weather={WEATHER_SNAPSHOT}
          onOpenDetail={() => handleSelectNav("cuaca-maklumat")}
        />

        <!-- Operational Summary Metrics -->
        <MetricSummaryRow
          metrics={DASHBOARD_METRICS}
          onSelectMetric={(id) => handleSelectNav(id)}
        />

        <!-- Cases & Agent Activity -->
        <div class="grid grid-cols-1 gap-6 lg:grid-cols-12">
          <div class="lg:col-span-7">
            <RecentCasesCard
              cases={filteredCases}
              onSelectCase={handleSelectCase}
              onViewAll={() => handleSelectNav("persetujuan")}
            />
          </div>

          <div class="lg:col-span-5">
            <AgentActivityCard
              activities={AGENT_ACTIVITIES}
              onViewHistory={() => handleSelectNav("pusat-ai")}
            />
          </div>
        </div>
        {/if}

        <!-- Subtle footer link back to landing if needed -->
        {#if onNavigate}
          <footer
            class="flex items-center justify-between border-t border-[#F1F5F9] pt-4 text-xs text-[#94A3B8]"
          >
            <span>Seashift · Mode Simulasi</span>
            <a
              href="/"
              onclick={(e) => {
                e.preventDefault();
                onNavigate("/");
              }}
              class="font-medium text-[#64748B] transition-colors hover:text-[#0F172A]"
            >
              Kembali ke beranda
            </a>
          </footer>
        {/if}
      </div>
    </main>
  </div>
</div>
