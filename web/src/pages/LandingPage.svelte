<!--
  LandingPage.svelte
  Halaman utama Seashift dengan tiga adegan yang mengalir mengikuti gulir:
  - Scene 1 (Hero)       : Poster kapal senja dengan menu, judul, dan tombol aksi
  - Scene 2 (Masalah)    : Pemaparan masalah nyata operator open trip saat cuaca buruk
  - Scene 3 (Cara Kerja) : Peta alur antar-pulau yang menjelaskan cara kerja AI Agent
-->
<script lang="ts">
  import { onMount } from "svelte";
  import AgentFlowSection from "../components/landing/AgentFlowSection.svelte";
  import HeroPoster from "../components/landing/HeroPoster.svelte";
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

  // Jeda lembut antara posisi gulir dan gerak ilustrasi, dalam milidetik
  const GLIDE_MS = 110;

  let mainEl: HTMLElement | undefined = $state();
  let activeScene = $state(0);

  // Adegan 0-2 adalah Hero, Masalah, dan Cara Kerja; anak ke-3 adalah footer
  function getSections(): HTMLElement[] {
    return mainEl ? (Array.from(mainEl.children).slice(0, 4) as HTMLElement[]) : [];
  }

  function goToScene(index: number) {
    const target = getSections()[index];
    if (!target) return;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    window.scrollTo({ top: target.offsetTop, behavior: reduced ? "instant" : "smooth" });
  }

  onMount(() => {
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const sections = getSections();
    const shown = sections.map(() => -1);
    let rafId = 0;
    let lastTime = 0;

    // --masuk: 0 saat bagian baru mengintip di tepi bawah layar, 1 saat sudah penuh terlihat.
    // Hero memakai --keluar: 0 di puncak halaman, 1 saat sudah tergulir habis.
    function tick(time: number) {
      rafId = 0;
      const vh = window.innerHeight;
      const top = window.scrollY;
      const boxes = sections.map((el) => ({ top: el.offsetTop, height: el.offsetHeight }));

      let current = 0;
      for (let i = 1; i < 3; i++) if (top >= boxes[i].top - vh / 2) current = i;
      activeScene = current;

      if (reducedMotion.matches) {
        for (const el of sections) {
          el.style.removeProperty("--masuk");
          el.style.removeProperty("--keluar");
        }
        shown.fill(-1);
        lastTime = 0;
        return;
      }

      const ease = 1 - Math.exp(-(lastTime ? Math.min(time - lastTime, 50) : 16) / GLIDE_MS);
      let moving = false;
      boxes.forEach((box, i) => {
        const raw = i === 0 ? top / vh : (top + vh - box.top) / Math.min(box.height, vh);
        const target = Math.min(Math.max(raw, 0), 1);
        const gap = target - shown[i];
        // Muat pertama langsung ke posisi akhir, tanpa meluncur
        const next = shown[i] < 0 || Math.abs(gap) < 0.0005 ? target : shown[i] + gap * ease;
        if (next !== target) moving = true;
        if (next === shown[i]) return;
        shown[i] = next;
        sections[i].style.setProperty(i === 0 ? "--keluar" : "--masuk", next.toFixed(4));
      });
      lastTime = moving ? time : 0;
      if (moving) rafId = requestAnimationFrame(tick);
    }

    function schedule() {
      if (!rafId) rafId = requestAnimationFrame(tick);
    }

    schedule();
    window.addEventListener("scroll", schedule, { passive: true });
    window.addEventListener("resize", schedule, { passive: true });
    reducedMotion.addEventListener("change", schedule);
    return () => {
      cancelAnimationFrame(rafId);
      window.removeEventListener("scroll", schedule);
      window.removeEventListener("resize", schedule);
      reducedMotion.removeEventListener("change", schedule);
    };
  });
</script>

<main
  bind:this={mainEl}
  class="relative w-full bg-[#FAF7F0] text-[#102A3A]"
>
  <!-- Scene 1: Hero 1 layar penuh -->
  <section
    aria-labelledby="hero-heading"
    class="hero-scene relative z-10 flex h-dvh w-full shrink-0 flex-col justify-center overflow-hidden bg-[#FAF7F0]"
  >
    <div
      class="hero-stage relative flex h-full w-full flex-1 flex-col justify-center"
    >
      <HeroPoster {onNavigate} onSelectScene={goToScene} />

      <!-- Senja menggelap menjadi badai saat berpindah ke Scene 2 -->
      <div
        class="hero-veil pointer-events-none absolute inset-0 z-20 bg-[#0E2938]"
        aria-hidden="true"
      ></div>
    </div>
  </section>

  <!-- Scene 2: Masalah yang diselesaikan Seashift (1 layar penuh) -->
  <div class="relative z-20 min-h-dvh w-full">
    <ProblemSection />
  </div>

  <!-- Scene 3: Peta alur cara kerja AI Agent Seashift (1 layar penuh) -->
  <div class="relative z-30 min-h-dvh w-full">
    <AgentFlowSection />
  </div>

  <!-- Footer penutup -->
  <LandingFooter {onNavigate} onSelectScene={goToScene} />

  <!-- Indikator posisi scene yang minimal di sisi kanan (desktop) -->
  <nav
    aria-label="Navigasi scene"
    class={[
      "fixed top-1/2 right-5 z-40 hidden -translate-y-1/2 flex-col items-center gap-2.5",
      // Hero sudah punya menu sendiri
      activeScene !== 0 && "sm:flex",
    ]}
  >
    {#each sceneLabels as label, index (label)}
      <button
        type="button"
        onclick={() => goToScene(index)}
        aria-label={label}
        aria-current={activeScene === index ? "step" : undefined}
        class={[
          "w-1.5 cursor-pointer rounded-full transition-all duration-300",
          activeScene === index ? "h-7" : "h-2 opacity-50 hover:opacity-100",
          // Scene Masalah berlatar laut gelap
          activeScene === 1 ? "bg-[#FAF7F0]" : "bg-[#176B73]",
        ]}
      ></button>
    {/each}
  </nav>
</main>

<style>
  /* Hero tertahan di belakang selagi badai naik menutupinya */
  .hero-stage {
    translate: 0 calc(var(--keluar, 0) * 42vh);
    will-change: translate;
  }

  .hero-veil {
    opacity: calc(var(--keluar, 0) * 0.85);
    will-change: opacity;
  }
</style>
