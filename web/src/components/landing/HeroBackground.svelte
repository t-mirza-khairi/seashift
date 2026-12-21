<!--
  HeroBackground.svelte
  Menyusun seluruh lapisan latar belakang laut senja:
  1. Foto laut dan kepulauan Indonesia saat senja (tanpa kapal)
  2. Lapisan ombak belakang (jauh)
  3. Animasi kapal cepat bergerak dari kiri ke kanan lalu berhenti & bergoyang terkena ombak
  4. Lapisan ombak depan (dekat layar)
  5. Gradasi tipis untuk keterbacaan teks & badge suasana di pojok kanan bawah
-->
<script lang="ts">
  import AnimatedShip from "./AnimatedShip.svelte";
  import AnimatedWaves from "./AnimatedWaves.svelte";
</script>

<!-- Lapisan 1: Foto pemandangan laut & pulau senja -->
<div class="pointer-events-none absolute inset-0" aria-hidden="true">
  <img
    src="/images/hero-laut-senja.jpg"
    alt=""
    fetchpriority="high"
    decoding="async"
    class="h-full w-full object-cover object-center"
  />
</div>

<!-- Lapisan 2: Ombak dan kilau air di kejauhan (di belakang kapal) -->
<AnimatedWaves layer="back" />

<!-- Lapisan 3: Kapal cepat yang berlayar dari jauh mendekati layar -->
<AnimatedShip />

<!-- Lapisan 4: Ombak air laut di bagian depan (menutupi dasar lambung kapal) -->
<AnimatedWaves layer="front" />

<!-- Lapisan 5: Gradasi halus agar navbar & kartu kiri tetap kontras -->
<div
  class="pointer-events-none absolute inset-0 bg-gradient-to-r from-[#091E2B]/32 via-transparent to-[#091E2B]/12"
  aria-hidden="true"
></div>
<div
  class="pointer-events-none absolute inset-x-0 top-0 h-28 bg-gradient-to-b from-[#091E2B]/25 to-transparent"
  aria-hidden="true"
></div>

<!-- Badge suasana senja di pojok kanan bawah -->
<div
  class="pointer-events-none absolute right-5 bottom-5 z-10 hidden sm:right-8 sm:bottom-6 sm:flex lg:right-12"
>
  <div
    class="inline-flex items-center gap-2 rounded-full border border-white/15 bg-[#102A3A]/75 px-4 py-2 text-xs font-medium text-[#F6F2E9] shadow-lg backdrop-blur-md"
  >
    <span class="h-1.5 w-1.5 rounded-full bg-[#E89B54]" aria-hidden="true"></span>
    <span>Senja di perairan Indonesia</span>
  </div>
</div>
