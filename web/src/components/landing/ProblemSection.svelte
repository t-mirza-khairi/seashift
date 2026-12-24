<!--
  ProblemSection.svelte
  Scene 2 pada Landing Page: memaparkan permasalahan nyata operator open trip bahari
  saat cuaca buruk atau penutupan pelayaran terjadi mendadak.
  Muncul dengan transisi bertahap saat pengguna menggulir keluar dari Hero.
-->
<script lang="ts">
  import { onMount } from "svelte";

  let {
    isActive = false,
  }: {
    isActive?: boolean;
  } = $props();

  type ProblemItem = {
    id: "scattered" | "calculation" | "untracked";
    title: string;
    description: string;
  };

  const problems: ProblemItem[] = [
    {
      id: "scattered",
      title: "Data tersebar di banyak tempat",
      description:
        "Peringatan BMKG dicek manual, jadwal trip di spreadsheet, kapal kosong di ingatan owner, dan jawaban peserta menumpuk di WhatsApp.",
    },
    {
      id: "calculation",
      title: "Hitungan refund rawan meleset",
      description:
        "Menghitung refund, voucher, dan biaya vendor seperti dermaga atau katering di Excel saat situasi genting mudah berujung rugi atau komplain.",
    },
    {
      id: "untracked",
      title: "Rekap peserta tanpa jejak rapi",
      description:
        "Lima trip saja bisa memicu seratus percakapan WhatsApp. Persetujuan owner lewat chat membuat status keputusan dan refund sulit dilacak.",
    },
  ];

  let sectionEl: HTMLElement | undefined = $state();
  let observedVisible = $state(false);
  let isVisible = $derived(isActive || observedVisible);

  onMount(() => {
    if (!sectionEl) return;

    const prefersReducedMotion = window.matchMedia(
      "(prefers-reduced-motion: reduce)",
    ).matches;

    if (prefersReducedMotion || typeof IntersectionObserver === "undefined") {
      observedVisible = true;
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            observedVisible = true;
            observer.disconnect();
            break;
          }
        }
      },
      {
        threshold: 0.16,
      },
    );

    observer.observe(sectionEl);
    return () => observer.disconnect();
  });
</script>

<section
  bind:this={sectionEl}
  id="masalah"
  aria-labelledby="problem-heading"
  class={[
    "problem-scene relative z-20 flex min-h-dvh flex-col justify-center overflow-hidden bg-[#FAF7F0] px-5 py-16 sm:px-8 sm:py-20 lg:px-12 lg:py-16",
    isVisible && "is-visible",
  ]}
>
  <!-- Anchor kompatibilitas untuk tautan gulir dari HeroCard -->
  <div id="tentang-kami" class="pointer-events-none absolute -top-2"></div>

  <!-- Transisi lembut dari dasar laut senja (Hero) ke latar krem hangat (Scene 2) -->
  <div
    class="pointer-events-none absolute inset-x-0 top-0 h-28 bg-gradient-to-b from-[#0E2938]/14 via-[#E9E2D4]/45 to-transparent"
    aria-hidden="true"
  ></div>

  <!-- Tekstur garis horizon halus di latar belakang -->
  <div
    class="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-[#D8CFC0] to-transparent"
    aria-hidden="true"
  ></div>

  <div class="relative mx-auto w-full max-w-[1120px]">
    <!-- Header Scene 2 -->
    <header class="scene-reveal max-w-[660px]" style="--delay: 0ms;">
      <p
        class="inline-flex items-center gap-2 text-[11.5px] font-semibold tracking-[0.14em] text-[#176B73] uppercase"
      >
        <svg
          class="h-3.5 w-3.5 shrink-0"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.65"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M2 5.5c1.6-1.3 3.2-1.3 4.8 0s3.2 1.3 4.8 0 2.4-.9 2.4-.9" />
          <path d="M2 10.5c1.6-1.3 3.2-1.3 4.8 0s3.2 1.3 4.8 0 2.4-.9 2.4-.9" />
        </svg>
        <span>Masalah yang kami selesaikan</span>
      </p>

      <h2
        id="problem-heading"
        class="mt-4 font-display text-[2.1rem] leading-[1.12] tracking-[-0.02em] text-[#102A3A] sm:text-[2.75rem] lg:text-[3.1rem]"
      >
        <span class="block font-bold">Badai datang H-1.</span>
        <span class="block font-medium italic text-[#16515D]">
          Semua masih serba manual.
        </span>
      </h2>
    </header>

    <!-- 3 Kartu Permasalahan Utama -->
    <div class="mt-12 grid grid-cols-1 gap-5 md:grid-cols-3 lg:mt-14 lg:gap-6">
      {#each problems as item, index (item.id)}
        <article
          class="problem-card scene-reveal flex flex-col rounded-[20px] border border-[#E7DFD2] bg-[#FFFDF9] p-6 transition-[transform,border-color,box-shadow] duration-300 sm:p-7"
          style={`--delay: ${130 + index * 95}ms;`}
        >
          <div class="flex items-start gap-3">
            <span
              class="mt-0.5 inline-flex h-5 w-5 shrink-0 items-center justify-center text-[#176B73]"
              aria-hidden="true"
            >
              {#if item.id === "scattered"}
                <!-- Ikon data tersebar (BMKG, spreadsheet, chat) -->
                <svg
                  class="h-[19px] w-[19px]"
                  viewBox="0 0 20 20"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.65"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <rect x="2.5" y="3" width="6" height="6" rx="1.4" />
                  <rect x="11.5" y="3" width="6" height="6" rx="1.4" />
                  <rect x="7" y="11.5" width="6" height="5.5" rx="1.4" />
                  <path d="M5.5 9v1.5c0 .7.5 1.2 1.2 1.2H7" />
                  <path d="M14.5 9v1.5c0 .7-.5 1.2-1.2 1.2H13" />
                </svg>
              {:else if item.id === "calculation"}
                <!-- Ikon hitungan refund & kas -->
                <svg
                  class="h-[19px] w-[19px]"
                  viewBox="0 0 20 20"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.65"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <rect x="3.5" y="2.5" width="13" height="15" rx="2" />
                  <path d="M6.5 6h7" />
                  <path d="M6.5 10h2.5" />
                  <path d="M11 10h2.5" />
                  <path d="M6.5 13.5h2.5" />
                  <path d="M12.25 12.25v2.5" />
                  <path d="M11 13.5h2.5" />
                </svg>
              {:else}
                <!-- Ikon rekap chat & jejak keputusan -->
                <svg
                  class="h-[19px] w-[19px]"
                  viewBox="0 0 20 20"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.65"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                >
                  <path
                    d="M4 4.5h10a1.5 1.5 0 0 1 1.5 1.5v5.5A1.5 1.5 0 0 1 14 13H8.5L5 15.8V13H4a1.5 1.5 0 0 1-1.5-1.5V6A1.5 1.5 0 0 1 4 4.5Z"
                  />
                  <path d="M6.5 8.5h5" />
                  <path d="M15.5 9.5h1a1.5 1.5 0 0 1 1.5 1.5v4a1.5 1.5 0 0 1-1.5 1.5H15v1.8l-2.4-1.8H10" />
                </svg>
              {/if}
            </span>

            <h3
              class="text-[16px] font-semibold leading-[1.35] tracking-[-0.01em] text-[#102A3A]"
            >
              {item.title}
            </h3>
          </div>

          <p class="mt-3.5 text-[14.5px] leading-[1.68] text-[#4E646F]">
            {item.description}
          </p>
        </article>
      {/each}
    </div>

    <!-- Kutipan Penutup Scene 2 -->
    <figure
      class="scene-reveal mx-auto mt-14 max-w-[64ch] text-center lg:mt-16"
      style="--delay: 420ms;"
    >
      <blockquote
        class="text-[15.5px] leading-[1.72] font-normal text-[#455B66] sm:text-[16.5px]"
      >
        <span
          class="mr-1 font-display text-[1.4em] leading-none text-[#176B73]"
          aria-hidden="true"
        >
          &ldquo;
        </span>
        Penjadwalan ulang bukan gagal karena badainya, tetapi karena keputusan,
        hitungan uang, dan pilihan peserta tidak tertata dalam satu alur.
        <span
          class="ml-1 font-display text-[1.4em] leading-none text-[#176B73]"
          aria-hidden="true"
        >
          &rdquo;
        </span>
      </blockquote>
    </figure>
  </div>
</section>

<style>
  .problem-card {
    box-shadow: 0 10px 28px -18px rgba(16, 42, 58, 0.14);
  }

  .problem-card:hover {
    border-color: #c8dcd7;
    transform: translateY(-2px);
    box-shadow: 0 16px 32px -18px rgba(16, 42, 58, 0.2);
  }

  /* Transisi masuk Scene 2 saat digulir dari Hero */
  .scene-reveal {
    opacity: 0;
    transform: translateY(22px);
    filter: blur(4px);
    transition:
      opacity 680ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
      transform 760ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
      filter 680ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms);
    will-change: opacity, transform, filter;
  }

  .problem-scene.is-visible .scene-reveal {
    opacity: 1;
    transform: translateY(0);
    filter: blur(0);
  }

  /* Setelah kartu tampil, kembalikan transisi khusus hover agar responsif tanpa delay */
  .problem-scene.is-visible .problem-card {
    transition:
      opacity 680ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
      transform 280ms cubic-bezier(0.16, 1, 0.3, 1),
      filter 680ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
      border-color 220ms ease,
      box-shadow 260ms ease;
  }

  @media (prefers-reduced-motion: reduce) {
    .scene-reveal {
      opacity: 1;
      transform: none;
      filter: none;
      transition: none;
    }

    .problem-card:hover {
      transform: none;
    }
  }
</style>
