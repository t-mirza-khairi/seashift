<script lang="ts">
  import { onMount } from "svelte";
  import LandingPage from "./pages/LandingPage.svelte";
  import LoginPage from "./pages/LoginPage.svelte";
  import RegisterPage from "./pages/RegisterPage.svelte";
  import DashboardPage from "./pages/DashboardPage.svelte";
  import OptionLinkPage from "./pages/OptionLinkPage.svelte";
  import JoinPage from "./pages/JoinPage.svelte";
  import { authStore } from "./lib/stores/auth.svelte";

  // Sementara false selama pengembangan UI dashboard; ubah ke true saat proteksi login siap diaktifkan.
  const REQUIRE_AUTH_FOR_DASHBOARD = false;

  // State rute aktif berbasis History API agar "/" membuka LandingPage dan "/masuk" membuka LoginPage
  let currentPath = $state(normalizePath(window.location.pathname));
  const isDashboard = $derived(currentPath === "/dashboard" || currentPath.startsWith("/dashboard/"));
  // Tautan Opsi publik untuk Peserta: /opsi/{token}, tanpa login.
  const optionToken = $derived(currentPath.startsWith("/opsi/") ? currentPath.slice("/opsi/".length) : null);

  function normalizePath(path: string): string {
    const cleaned = path.replace(/\/+$/, "");
    return cleaned === "" ? "/" : cleaned;
  }

  function navigate(path: string, replace = false) {
    const target = normalizePath(path);
    if (target === currentPath) return;
    if (isDashboard && !replace) {
      window.history.replaceState({ ...window.history.state, scrollY: window.scrollY }, "");
    }
    if (replace) {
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
    navigate("/masuk", true);
  }

  onMount(() => {
    // Peserta di Tautan Opsi tidak login; jangan memeriksa sesi (/api/me).
    if (!currentPath.startsWith("/opsi/")) void authStore.init();

    const handlePopState = (event: PopStateEvent) => {
      currentPath = normalizePath(window.location.pathname);
      if (isDashboard) {
        requestAnimationFrame(() => window.scrollTo(0, event.state?.scrollY ?? 0));
      }
    };

    window.addEventListener("popstate", handlePopState);
    return () => window.removeEventListener("popstate", handlePopState);
  });

  // Proteksi rute: /dashboard butuh sesi aktif jika REQUIRE_AUTH_FOR_DASHBOARD aktif
  $effect(() => {
    if (!REQUIRE_AUTH_FOR_DASHBOARD || !authStore.initialized) return;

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

{#if optionToken}
  <OptionLinkPage token={optionToken} />
{:else if currentPath === "/masuk" || currentPath === "/login"}
  <LoginPage onNavigate={navigate} />
{:else if currentPath === "/daftar" || currentPath === "/register"}
  <RegisterPage onNavigate={navigate} />
{:else if isDashboard}
  {#if REQUIRE_AUTH_FOR_DASHBOARD && !authStore.initialized}
    <div
      class="flex min-h-dvh items-center justify-center bg-[#FAF9F4] text-sm font-medium text-[#4A6670]"
      role="status"
      aria-live="polite"
    >
      Memeriksa sesi...
    </div>
  {:else if !REQUIRE_AUTH_FOR_DASHBOARD || authStore.isAuthenticated}
    <DashboardPage
      path={currentPath}
      onNavigate={navigate}
      session={authStore.session}
      onLogout={handleLogout}
    />
  {/if}
{:else if currentPath === "/join"}
  <JoinPage onNavigate={navigate} />
{:else}
  <LandingPage onNavigate={navigate} />
{/if}
