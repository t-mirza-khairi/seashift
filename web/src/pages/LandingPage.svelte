<!--
  LandingPage.svelte
  Halaman utama Seashift (1 layar penuh).
  Komponen dipisah ke folder `src/components/landing/` agar mudah dibaca dan dikembangkan:
  - LandingNavbar  : Navbar sudut bulat 20px (logo + nama Seashift)
  - HeroBackground : Latar laut senja + animasi kapal (kiri ke kanan lalu berhenti) + animasi ombak
  - HeroCard       : Kartu informasi utama di sisi kiri
-->
<script lang="ts">
  import LandingNavbar from "../components/landing/LandingNavbar.svelte";
  import HeroBackground from "../components/landing/HeroBackground.svelte";
  import HeroCard from "../components/landing/HeroCard.svelte";

  let {
    onNavigate,
  }: {
    onNavigate?: (path: string) => void;
  } = $props();
</script>

<main class="bg-[#FAF7F0] text-[#102A3A]">
  <!-- Hero 1 layar penuh -->
  <section
    aria-labelledby="hero-heading"
    class="relative flex min-h-dvh w-full flex-col justify-between overflow-hidden bg-[#0E2938] lg:h-dvh"
  >
    <!-- Latar laut senja, animasi ombak, dan kapal berjalan mendekat -->
    <HeroBackground />

    <!-- Navbar mengambang sudut bulat 20px -->
    <LandingNavbar {onNavigate} />

    <!-- Kartu editorial utama di sisi kiri -->
    <div
      class="relative z-10 flex flex-1 items-center px-4 py-8 sm:px-8 lg:px-12 lg:py-6"
    >
      <div class="mx-auto w-full max-w-[1360px]">
        <HeroCard {onNavigate} />
      </div>
    </div>
  </section>

  <!-- Bagian Tentang Kami bisa ditambahkan di bawah ini -->
  <div id="tentang-kami"></div>
</main>
