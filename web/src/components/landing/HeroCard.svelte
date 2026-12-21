<!--
  HeroCard.svelte
  Kartu informasi utama di sisi kiri halaman Landing Page.
  Berisi judul, deskripsi singkat, tombol "Jelajahi rute",
  dan tautan gulir ke bagian bawah (#tentang-kami).
-->
<script lang="ts">
  let {
    onNavigate,
  }: {
    onNavigate?: (path: string) => void;
  } = $props();

  // Mengarahkan tombol utama ke halaman /masuk tanpa reload penuh
  function handleExploreClick(event: MouseEvent) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate("/masuk");
  }
</script>

<div
  class="hero-card w-full max-w-[388px] rounded-[24px] border border-[#ECE5D8] bg-[#FAF7F0] p-7 shadow-2xl sm:max-w-[404px] sm:p-9"
>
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

  <!-- Tombol Aksi Utama -->
  <div class="mt-7">
    <a
      href="/masuk"
      onclick={handleExploreClick}
      class="group inline-flex items-center gap-3 rounded-full bg-[#16515D] px-6 py-3.5 text-sm font-semibold text-[#FAF7F0] shadow-md transition duration-200 hover:bg-[#113F49] active:scale-[0.98]"
    >
      <span>Jelajahi rute</span>
      <svg
        class="h-4 w-4 transition-transform duration-200 group-hover:translate-x-0.5"
        viewBox="0 0 16 16"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="M3.5 8h9" />
        <path d="M8.75 4.25 12.5 8l-3.75 3.75" />
      </svg>
    </a>
  </div>

  <!-- Garis pemisah & tautan gulir ke bagian Tentang Kami -->
  <div class="mt-7 border-t border-[#E4DDD0] pt-5">
    <a
      href="#tentang-kami"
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
