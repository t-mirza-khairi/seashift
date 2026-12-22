<script lang="ts">
  import { onMount } from "svelte";
  import LandingPage from "./pages/LandingPage.svelte";
  import LoginPage from "./pages/LoginPage.svelte";
  import RegisterPage from "./pages/RegisterPage.svelte";

  // State rute aktif berbasis History API agar "/" membuka LandingPage dan "/masuk" membuka LoginPage
  let currentPath = $state(normalizePath(window.location.pathname));

  function normalizePath(path: string): string {
    const cleaned = path.replace(/\/+$/, "");
    return cleaned === "" ? "/" : cleaned;
  }

  function navigate(path: string) {
    const target = normalizePath(path);
    if (target === currentPath) return;
    window.history.pushState({}, "", target);
    currentPath = target;
    window.scrollTo({ top: 0 });
  }

  onMount(() => {
    const handlePopState = () => {
      currentPath = normalizePath(window.location.pathname);
    };

    window.addEventListener("popstate", handlePopState);
    return () => window.removeEventListener("popstate", handlePopState);
  });

  // Perbarui judul tab browser sesuai halaman yang sedang dibuka
  $effect(() => {
    if (currentPath === "/masuk" || currentPath === "/login") {
      document.title = "Masuk — Seashift";
    } else if (currentPath === "/daftar" || currentPath === "/register") {
      document.title = "Daftar — Seashift";
    } else {
      document.title = "Seashift";
    }
  });
</script>

{#if currentPath === "/masuk" || currentPath === "/login"}
  <LoginPage onNavigate={navigate} />
{:else if currentPath === "/daftar" || currentPath === "/register"}
  <RegisterPage onNavigate={navigate} />
{:else}
  <LandingPage onNavigate={navigate} />
{/if}
