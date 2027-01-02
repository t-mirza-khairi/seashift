<script lang="ts">
  import { onMount } from "svelte";
  import LandingPage from "./pages/LandingPage.svelte";
  import LoginPage from "./pages/LoginPage.svelte";
  import RegisterPage from "./pages/RegisterPage.svelte";
  import DashboardPage from "./pages/DashboardPage.svelte";
  import OptionLinkPage from "./pages/OptionLinkPage.svelte";
  import JoinPage from "./pages/JoinPage.svelte";
  import DemoRoleSwitcher from "./components/layout/DemoRoleSwitcher.svelte";
  import { demoReset } from "./lib/api/auth";
  import { ApiError } from "./lib/api/client";
  import { fetchOutbox } from "./lib/api/outbox";
  import type { OutboxMessage } from "./lib/types/followup";
  import {
    DEFAULT_DEMO_OPTION_TOKEN,
    isDemoSession,
    resolveParticipantTarget,
    type DemoParticipantLink,
    type DemoView,
  } from "./lib/demoSwitcher";
  import { authStore } from "./lib/stores/auth.svelte";

  // Penanda tab agar reload di /opsi/* tetap memulihkan bar demo tanpa mengirim /api/me untuk Peserta sungguhan.
  const DEMO_TAB_HINT_KEY = "seashift.demo.active";

  // State rute aktif berbasis History API agar "/" membuka LandingPage dan "/masuk" membuka LoginPage
  let currentPath = $state(normalizePath(window.location.pathname));
  const isDashboard = $derived(currentPath === "/dashboard" || currentPath.startsWith("/dashboard/"));
  // Tautan Opsi publik untuk Peserta: /opsi/{token}, tanpa login.
  const optionToken = $derived(currentPath.startsWith("/opsi/") ? currentPath.slice("/opsi/".length) : null);

  const isDemo = $derived(isDemoSession(authStore.session));
  let lastDashboardPath = $state("/dashboard");
  let demoSwitching = $state(false);
  let demoSwitchError = $state("");
  let demoResetting = $state(false);
  let demoNotice = $state("");
  // Naik setiap demo diulang, supaya Dashboard dibuat ulang dengan data awal.
  let demoRun = $state(0);
  let demoParticipantLinks = $state<DemoParticipantLink[]>([]);
  let demoParticipantPreview = $state(false);

  function hasDemoTabHint(): boolean {
    try {
      return sessionStorage.getItem(DEMO_TAB_HINT_KEY) === "1";
    } catch {
      return false;
    }
  }

  function setDemoTabHint(active: boolean) {
    try {
      if (active) sessionStorage.setItem(DEMO_TAB_HINT_KEY, "1");
      else sessionStorage.removeItem(DEMO_TAB_HINT_KEY);
    } catch {
      // Abaikan bila penyimpanan diblokir browser privat.
    }
  }

  function normalizePath(path: string): string {
    const cleaned = path.replace(/\/+$/, "");
    return cleaned === "" ? "/" : cleaned;
  }

  function isDashboardPath(path: string): boolean {
    return path === "/dashboard" || path.startsWith("/dashboard/");
  }

  function navigate(path: string, replace = false) {
    let target = normalizePath(path);
    let shouldReplace = replace;
    if (isDashboardPath(target) && authStore.initialized && !authStore.isAuthenticated) {
      target = "/masuk";
      shouldReplace = true;
    }
    if (target === currentPath) return;
    demoNotice = "";
    if (isDashboard && !shouldReplace) {
      window.history.replaceState({ ...window.history.state, scrollY: window.scrollY }, "");
    }
    if (shouldReplace) {
      window.history.replaceState({}, "", target);
    } else {
      window.history.pushState({}, "", target);
    }
    currentPath = target;
    window.scrollTo({ top: 0 });
  }

  async function handleLogout() {
    try {
      await authStore.signOut();
    } catch {
      // State lokal tetap dibersihkan di authStore.signOut()
    }
    lastDashboardPath = "/dashboard";
    demoParticipantLinks = [];
    demoParticipantPreview = false;
    demoSwitchError = "";
    demoNotice = "";
    setDemoTabHint(false);
    navigate("/masuk", true);
  }

  async function handleDemoSwitch(target: DemoView) {
    if (!isDemoSession(authStore.session) || demoSwitching) return;
    demoSwitching = true;
    demoSwitchError = "";
    demoNotice = "";
    try {
      if (target === "participant") {
        if (isDashboard) lastDashboardPath = currentPath;
        let messages: OutboxMessage[] = [];
        try {
          messages = await fetchOutbox();
        } catch {
          // Jatuh ke pratinjau contoh bila Outbox belum tersedia.
        }
        const resolved = resolveParticipantTarget(messages);
        demoParticipantLinks = resolved.links;
        demoParticipantPreview = resolved.isPreview;
        navigate("/opsi/" + resolved.token);
        return;
      }

      if (authStore.session?.user.role !== target) {
        await authStore.switchDemoRole(target);
      }
      if (!isDashboard) {
        navigate(lastDashboardPath);
      }
    } catch {
      demoSwitchError = "Gagal berpindah peran. Coba lagi.";
    } finally {
      demoSwitching = false;
    }
  }

  async function handleDemoReset() {
    if (!isDemoSession(authStore.session) || demoResetting) return;
    demoResetting = true;
    demoSwitchError = "";
    demoNotice = "";
    try {
      await demoReset();
      demoParticipantLinks = [];
      demoParticipantPreview = false;
      lastDashboardPath = "/dashboard";
      demoRun += 1;
      navigate("/dashboard");
      demoNotice = "Data demo sudah kembali ke awal.";
    } catch (error) {
      demoSwitchError = error instanceof ApiError && error.code === "demo_reset_cooldown"
        ? `${error.message.charAt(0).toUpperCase()}${error.message.slice(1)}.`
        : "Gagal mengulang demo. Coba lagi.";
    } finally {
      demoResetting = false;
    }
  }

  function handleDemoSelectParticipant(token: string) {
    if (!isDemoSession(authStore.session)) return;
    navigate("/opsi/" + token);
  }

  onMount(() => {
    const handlePopState = (event: PopStateEvent) => {
      currentPath = normalizePath(window.location.pathname);
      if (isDashboard) {
        requestAnimationFrame(() => window.scrollTo(0, event.state?.scrollY ?? 0));
      }
    };

    window.addEventListener("popstate", handlePopState);
    return () => window.removeEventListener("popstate", handlePopState);
  });

  // Peserta di Tautan Opsi tidak login; hanya cek sesi bila bukan /opsi/* atau tab ini sedang di mode demo.
  $effect(() => {
    if ((!currentPath.startsWith("/opsi/") || hasDemoTabHint()) && !authStore.initialized) {
      void authStore.init();
    }
  });

  $effect(() => {
    if (!authStore.initialized) return;
    setDemoTabHint(isDemo);
  });

  // Bila juri me-reload halaman /opsi/* saat sesi demo aktif, muat daftar tautan Peserta dari Outbox.
  $effect(() => {
    if (!optionToken || !isDemo || demoParticipantLinks.length > 0) return;
    const controller = new AbortController();
    void fetchOutbox(controller.signal)
      .then((messages) => {
        const resolved = resolveParticipantTarget(messages);
        demoParticipantLinks = resolved.links;
        demoParticipantPreview = resolved.isPreview && optionToken === DEFAULT_DEMO_OPTION_TOKEN;
      })
      .catch(() => {
        demoParticipantPreview = optionToken === DEFAULT_DEMO_OPTION_TOKEN;
      });
    return () => controller.abort();
  });

  // Proteksi rute ketat: /dashboard dan semua sub-rutenya wajib memiliki sesi aktif.
  $effect(() => {
    if (!authStore.initialized) return;

    if (isDashboard && !authStore.isAuthenticated) {
      navigate("/masuk", true);
    } else if (
      (currentPath === "/masuk" ||
        currentPath === "/login" ||
        currentPath === "/daftar" ||
        currentPath === "/register") &&
      authStore.isAuthenticated
    ) {
      navigate("/dashboard", true);
    }
  });

  // Perbarui judul tab browser sesuai halaman yang sedang dibuka
  $effect(() => {
    if (currentPath === "/masuk" || currentPath === "/login") {
      document.title = "Masuk — Seashift";
    } else if (currentPath === "/daftar" || currentPath === "/register") {
      document.title = "Daftar — Seashift";
    } else if (currentPath === "/join") {
      document.title = "Terima Undangan — Seashift";
    } else if (!isDashboard && !optionToken) {
      document.title = "Seashift";
    }
  });
</script>

{#snippet dashboardDemoBar()}
  {#if isDemo && authStore.session}
    <DemoRoleSwitcher
      active={authStore.session.user.role}
      switching={demoSwitching}
      error={demoSwitchError}
      resetting={demoResetting}
      notice={demoNotice}
      onSelect={handleDemoSwitch}
      onReset={handleDemoReset}
    />
  {/if}
{/snippet}

{#snippet participantDemoBar()}
  {#if isDemo}
    <DemoRoleSwitcher
      active="participant"
      compact={true}
      switching={demoSwitching}
      error={demoSwitchError}
      participantLinks={demoParticipantLinks}
      activeToken={optionToken}
      isPreview={demoParticipantPreview || optionToken === DEFAULT_DEMO_OPTION_TOKEN}
      resetting={demoResetting}
      notice={demoNotice}
      onSelect={handleDemoSwitch}
      onReset={handleDemoReset}
      onSelectParticipant={handleDemoSelectParticipant}
    />
  {/if}
{/snippet}

{#if optionToken}
  <OptionLinkPage
    token={optionToken}
    demoPreview={isDemo && optionToken === DEFAULT_DEMO_OPTION_TOKEN}
    demoBar={isDemo ? participantDemoBar : undefined}
  />
{:else if currentPath === "/masuk" || currentPath === "/login"}
  <LoginPage onNavigate={navigate} />
{:else if currentPath === "/daftar" || currentPath === "/register"}
  <RegisterPage onNavigate={navigate} />
{:else if isDashboard}
  {#if !authStore.initialized}
    <div
      class="flex min-h-dvh items-center justify-center bg-[#FAF9F4] text-sm font-medium text-[#4A6670]"
      role="status"
      aria-live="polite"
    >
      Memeriksa sesi...
    </div>
  {:else if authStore.session}
    {#key demoRun}
      <DashboardPage
        path={currentPath}
        onNavigate={navigate}
        session={authStore.session}
        onLogout={handleLogout}
        demoBar={isDemo ? dashboardDemoBar : undefined}
      />
    {/key}
  {:else}
    <div
      class="flex min-h-dvh items-center justify-center bg-[#FAF9F4] text-sm font-medium text-[#4A6670]"
      role="status"
      aria-live="polite"
    >
      Mengalihkan ke halaman masuk...
    </div>
  {/if}
{:else if currentPath === "/join"}
  <JoinPage onNavigate={navigate} />
{:else}
  <LandingPage onNavigate={navigate} />
{/if}
