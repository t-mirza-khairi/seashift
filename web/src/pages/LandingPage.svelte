<!--
  LandingPage.svelte
  Halaman utama Seashift berbasis perpindahan scene 1 layar penuh (full-viewport):
  - Scene 1 (Hero)       : Latar laut senja, animasi kapal & ombak, serta kartu pengantar
  - Scene 2 (Masalah)    : Pemaparan masalah nyata operator open trip saat cuaca buruk
  - Scene 3 (Cara Kerja) : Peta alur antar-pulau yang menjelaskan cara kerja AI Agent
-->
<script lang="ts">
  import { onMount } from "svelte";
  import AgentFlowSection from "../components/landing/AgentFlowSection.svelte";
  import HeroBackground from "../components/landing/HeroBackground.svelte";
  import HeroCard from "../components/landing/HeroCard.svelte";
  import LandingFooter from "../components/landing/LandingFooter.svelte";
  import ProblemSection from "../components/landing/ProblemSection.svelte";

  let {
    onNavigate,
  }: {
    onNavigate?: (path: string) => void;
  } = $props();

  const sceneLabels = [
    "Ke halaman utama",
    "Ke bagian masalah",
    "Ke cara kerja AI Agent",
  ];

  let scrollerEl: HTMLElement | undefined = $state();
  let heroSceneEl: HTMLElement | undefined = $state();
  let problemSceneEl: HTMLElement | undefined = $state();
  let agentSceneEl: HTMLElement | undefined = $state();

  let heroProgress = $state(0);
  let activeScene = $state(0);
  let prefersReducedMotion = false;
  let isTransitioning = false;
  let unlockTimer: number | undefined;

  function getSceneElements(): HTMLElement[] {
    return [heroSceneEl, problemSceneEl, agentSceneEl].filter(
      (el): el is HTMLElement => Boolean(el),
    );
  }

  function goToScene(index: number) {
    if (!scrollerEl) return;
    const scenes = getSceneElements();
    if (scenes.length === 0) return;

    const clamped = Math.max(0, Math.min(scenes.length - 1, index));
    const target = scenes[clamped];
    if (!target) return;

    activeScene = clamped;
    isTransitioning = true;
    window.clearTimeout(unlockTimer);

    scrollerEl.scrollTo({
      top: target.offsetTop,
      behavior: prefersReducedMotion ? "auto" : "smooth",
    });

    unlockTimer = window.setTimeout(
      () => {
        isTransitioning = false;
      },
      prefersReducedMotion ? 100 : 720,
    );
  }

  onMount(() => {
    if (!scrollerEl) return;

    prefersReducedMotion = window.matchMedia(
      "(prefers-reduced-motion: reduce)",
    ).matches;

    let rafId = 0;

    function syncScrollState() {
      rafId = 0;
      if (!scrollerEl) return;
      const scenes = getSceneElements();
      const vh = scrollerEl.clientHeight || 1;
      const top = scrollerEl.scrollTop;
      heroProgress = Math.min(Math.max(top / vh, 0), 1);

      let closest = 0;
      let minDist = Infinity;
      for (let i = 0; i < scenes.length; i++) {
        const dist = Math.abs(top - scenes[i].offsetTop);
        if (dist < minDist) {
          minDist = dist;
          closest = i;
        }
      }
      activeScene = closest;
    }

    function handleScroll() {
      if (!rafId) {
        rafId = window.requestAnimationFrame(syncScrollState);
      }
    }

    function handleWheel(event: WheelEvent) {
      if (!scrollerEl) return;
      if (Math.abs(event.deltaY) < 10) return;

      const scenes = getSceneElements();
      const currentEl = scenes[activeScene];
      if (!currentEl) return;

      const goingDown = event.deltaY > 0;
      const goingUp = event.deltaY < 0;

      if (isTransitioning) {
        event.preventDefault();
        return;
      }

      const sceneTop = currentEl.offsetTop;
      const sceneBottom = sceneTop + currentEl.offsetHeight;
      const viewTop = scrollerEl.scrollTop;
      const viewBottom = viewTop + scrollerEl.clientHeight;

      if (goingDown && activeScene < scenes.length - 1) {
        const atBottomOfScene = viewBottom >= sceneBottom - 6;
        if (atBottomOfScene) {
          event.preventDefault();
          goToScene(activeScene + 1);
        }
        return;
      }

      if (goingUp && activeScene > 0) {
        const atTopOfScene = viewTop <= sceneTop + 6;
        if (atTopOfScene) {
          event.preventDefault();
          goToScene(activeScene - 1);
        }
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      const tag = (event.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

      const scenes = getSceneElements();
      const currentEl = scenes[activeScene];
      if (!scrollerEl || !currentEl) return;

      const sceneTop = currentEl.offsetTop;
      const sceneBottom = sceneTop + currentEl.offsetHeight;
      const viewTop = scrollerEl.scrollTop;
      const viewBottom = viewTop + scrollerEl.clientHeight;

      if (event.key === "ArrowDown" || event.key === "PageDown") {
        if (activeScene < scenes.length - 1 && viewBottom >= sceneBottom - 6) {
          event.preventDefault();
          goToScene(activeScene + 1);
        }
      } else if (event.key === "ArrowUp" || event.key === "PageUp") {
        if (activeScene > 0 && viewTop <= sceneTop + 6) {
          event.preventDefault();
          goToScene(activeScene - 1);
        }
      }
    }

    syncScrollState();
    scrollerEl.addEventListener("scroll", handleScroll, { passive: true });
    scrollerEl.addEventListener("wheel", handleWheel, { passive: false });
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("resize", handleScroll, { passive: true });

    return () => {
      if (rafId) window.cancelAnimationFrame(rafId);
      window.clearTimeout(unlockTimer);
      scrollerEl?.removeEventListener("scroll", handleScroll);
      scrollerEl?.removeEventListener("wheel", handleWheel);
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("resize", handleScroll);
    };
  });
</script>

<main
  bind:this={scrollerEl}
  class="landing-scroller h-dvh w-full overflow-y-auto bg-[#FAF7F0] text-[#102A3A] snap-y snap-mandatory"
>
  <!-- Scene 1: Hero 1 layar penuh -->
  <section
    bind:this={heroSceneEl}
    aria-labelledby="hero-heading"
    class="hero-scene relative z-10 flex h-dvh w-full shrink-0 snap-start snap-always flex-col justify-center overflow-hidden bg-[#0E2938]"
    style={`--hero-p: ${heroProgress};`}
  >
    <div
      class="hero-stage relative flex h-full w-full flex-1 flex-col justify-center"
    >
      <!-- Latar laut senja, animasi ombak, dan kapal berjalan mendekat -->
      <HeroBackground />

      <!-- Judul di cakrawala, deskripsi, dan tombol aksi -->
      <div
        class="relative z-10 flex flex-1 items-center px-4 py-8 sm:px-8 lg:px-12 lg:py-6"
      >
        <div class="mx-auto w-full max-w-[1360px]">
          <HeroCard
            {onNavigate}
            onDemo={() => goToScene(2)}
            onScrollNext={() => goToScene(1)}
          />
        </div>
      </div>

      <!-- Lapisan redup lembut saat berpindah ke Scene 2 -->
      <div
        class="hero-veil pointer-events-none absolute inset-0 z-20 bg-[#0E2938]"
        aria-hidden="true"
      ></div>
    </div>
  </section>

  <!-- Scene 2: Masalah yang diselesaikan Seashift (1 layar penuh) -->
  <div
    bind:this={problemSceneEl}
    class="relative z-20 min-h-dvh w-full shrink-0 snap-start snap-always"
  >
    <ProblemSection isActive={activeScene >= 1 || heroProgress > 0.25} />
  </div>

  <!-- Scene 3: Peta alur cara kerja AI Agent Seashift (1 layar penuh) -->
  <div
    bind:this={agentSceneEl}
    class="relative z-30 min-h-dvh w-full shrink-0 snap-start snap-always"
  >
    <AgentFlowSection isActive={activeScene === 2} />
  </div>

  <!-- Footer penutup -->
  <LandingFooter {onNavigate} onSelectScene={goToScene} />

  <!-- Indikator posisi scene yang minimal di sisi kanan (desktop) -->
  <nav
    aria-label="Navigasi scene"
    class="fixed top-1/2 right-5 z-40 hidden -translate-y-1/2 flex-col items-center gap-2.5 sm:flex"
  >
    {#each sceneLabels as label, index (label)}
      <button
        type="button"
        onclick={() => goToScene(index)}
        aria-label={label}
        aria-current={activeScene === index ? "step" : undefined}
        class={[
          "w-1.5 cursor-pointer rounded-full transition-all duration-300",
          activeScene === index
            ? activeScene === 0
              ? "h-7 bg-[#FAF7F0] shadow-sm"
              : "h-7 bg-[#176B73]"
            : activeScene === 0
              ? "h-2 bg-[#FAF7F0]/55 hover:bg-[#FAF7F0]"
              : "h-2 bg-[#176B73]/30 hover:bg-[#176B73]/65",
        ]}
      ></button>
    {/each}
  </nav>
</main>

<style>
  .landing-scroller {
    scroll-behavior: smooth;
    overscroll-behavior-y: contain;
  }

  .hero-stage {
    transform: translate3d(0, calc(var(--hero-p, 0) * 18vh), 0)
      scale(calc(1 - var(--hero-p, 0) * 0.04));
    transform-origin: center center;
    will-change: transform;
  }

  .hero-veil {
    opacity: calc(var(--hero-p, 0) * 0.45);
    will-change: opacity;
  }

  @media (prefers-reduced-motion: reduce) {
    .landing-scroller {
      scroll-behavior: auto;
    }

    .hero-stage {
      transform: none;
    }

    .hero-veil {
      opacity: 0;
    }
  }
</style>
