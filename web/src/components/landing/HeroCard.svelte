<!--
  HeroCard.svelte
  Kartu informasi utama di sisi kiri halaman Landing Page.
  Berisi logo dan nama Seashift, judul, deskripsi singkat, tombol "Daftar", "Masuk", "Coba demo",
  dan tautan gulir ke bagian bawah (#tentang-kami).
-->
<script lang="ts">
  let {
    onNavigate,
    onDemo,
    onScrollNext,
  }: {
    onNavigate?: (path: string) => void;
    onDemo?: () => void;
    onScrollNext?: () => void;
  } = $props();

  // Menangani klik logo agar berpindah halaman tanpa reload browser
  function handleLogoClick(event: MouseEvent) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate("/");
  }

  // Mengarahkan tautan tombol ke rute tujuan tanpa reload penuh
  function handleRouteClick(event: MouseEvent, path: string) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate(path);
  }

  function handleScrollNextClick(event: MouseEvent) {
    if (!onScrollNext) return;
    event.preventDefault();
    onScrollNext();
  }
</script>

<div
  class="hero-card w-full max-w-[388px] rounded-[24px] border border-[#ECE5D8] bg-[#FAF7F0] p-7 shadow-2xl sm:max-w-[404px] sm:p-9"
>
  <!-- Logo & nama website di bagian kiri atas kartu -->
  <div class="mb-6">
    <a
      href="/"
      onclick={handleLogoClick}
      class="inline-flex items-center gap-2.5 rounded-xl py-0.5 pr-1 text-[#102A3A] transition hover:opacity-80"
      aria-label="Beranda Seashift"
    >
      <img
        src="/images/logo-seashift.png"
        alt=""
        width="36"
        height="36"
        decoding="async"
        class="h-9 w-9 shrink-0 object-contain"
      />
      <span class="text-lg font-bold tracking-tight text-[#102A3A]">
        Seashift
      </span>
    </a>
  </div>

  <!-- Label kecil di atas judul -->
  <div
    class="inline-flex items-center gap-2 text-[11px] font-semibold tracking-[0.14em] text-[#45606C] uppercase"
  >
    <svg
      class="h-3.5 w-4 shrink-0 text-[#16515D]"
      viewBox="0 0 18 12"
      fill="none"
      stroke="currentColor"
      stroke-width="1.6"
      stroke-linecap="round"
      aria-hidden="true"
    >
      <path
        d="M1.5 4.2C3.3 2.6 5.2 2.6 7 4.2C8.8 5.8 10.7 5.8 12.5 4.2C14 2.9 15.3 2.8 16.5 3.8"
      />
      <path
        d="M1.5 8.5C3.3 6.9 5.2 6.9 7 8.5C8.8 10.1 10.7 10.1 12.5 8.5C14 7.2 15.3 7.1 16.5 8.1"
      />
    </svg>
    <span>Pelayaran Antarpulau</span>
  </div>

  <!-- Judul Utama dengan 2 gaya huruf (tegas + miring) -->
  <h1
    id="hero-heading"
    class="mt-5 font-display text-[2.35rem] leading-[1.06] tracking-[-0.02em] text-[#102A3A] sm:text-[2.8rem]"
  >
    <span class="block font-bold">Menyeberang,</span>
    <span class="block font-medium italic text-[#16515D]">
      menjemput liburan.
    </span>
  </h1>

  <!-- Deskripsi singkat -->
  <p class="mt-5 max-w-[32ch] text-[15px] leading-[1.65] text-[#506670]">
    Awali liburan bersama Seashift dan jelajahi pulau-pulau Indonesia dengan
    kapal cepat.
  </p>

  <!-- Tombol Aksi Utama: Daftar, Masuk, dan Coba demo -->
  <div class="mt-7 space-y-2.5">
    <div class="grid grid-cols-2 gap-2.5">
      <a
        href="/daftar"
        onclick={(event) => handleRouteClick(event, "/daftar")}
        class="inline-flex items-center justify-center rounded-full bg-[#176B73] px-5 py-3 text-sm font-semibold text-[#FAF7F0] shadow-[0_8px_20px_-10px_rgba(17,63,73,0.65)] transition duration-200 hover:bg-[#113F49] active:scale-[0.98]"
      >
        Daftar
      </a>

      <a
        href="/masuk"
        onclick={(event) => handleRouteClick(event, "/masuk")}
        class="inline-flex items-center justify-center rounded-full border border-[#D8D0C3] bg-[#FFFDF9] px-5 py-3 text-sm font-semibold text-[#102A3A] transition duration-200 hover:border-[#176B73]/50 hover:bg-[#F3EFE6] active:scale-[0.98]"
      >
        Masuk
      </a>
    </div>

    <button
      type="button"
      onclick={() => onDemo?.()}
      class="inline-flex w-full cursor-pointer items-center justify-center rounded-full border border-[#D8D0C3] bg-[#FFFDF9] px-5 py-3 text-sm font-semibold text-[#102A3A] transition duration-200 hover:border-[#176B73]/50 hover:bg-[#F3EFE6] active:scale-[0.98]"
    >
      Coba demo
    </button>
  </div>

  <!-- Garis pemisah & tautan gulir ke bagian bawah -->
  <div class="mt-7 border-t border-[#E4DDD0] pt-5">
    <a
      href="#tentang-kami"
      onclick={handleScrollNextClick}
      class="group inline-flex items-center gap-2.5 text-[13px] font-medium text-[#16515D] transition hover:text-[#102A3A]"
    >
      <span
        class="inline-flex h-6 w-6 items-center justify-center rounded-full border border-[#CFC7B9] text-[#45606C] transition duration-200 group-hover:translate-y-0.5 group-hover:border-[#16515D] group-hover:text-[#16515D]"
      >
        <svg
          class="h-3 w-3"
          viewBox="0 0 12 12"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M6 2.25v7.5" />
          <path d="M3.25 7 6 9.75 8.75 7" />
        </svg>
      </span>
      <span>Panduan sebelum berangkat</span>
    </a>
  </div>
</div>

<style>
  /* Animasi halus saat kartu pertama kali muncul */
  .hero-card {
    animation: kartuMuncul 550ms ease-out both;
  }

  @keyframes kartuMuncul {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  /* Matikan animasi jika pengguna mengaktifkan mode hemat gerak */
  @media (prefers-reduced-motion: reduce) {
    .hero-card {
      animation: none;
    }
  }
</style>
