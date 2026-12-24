<!--
  AgentFlowSection.svelte
  Scene 3 pada Landing Page: menjelaskan cara kerja AI Agent Seashift
  melalui metafora peta pelayaran antar-pulau (nautical chart).
  Setiap pulau merepresentasikan satu tahap kerja agen dari pemicu hingga persetujuan Owner.
-->
<script lang="ts">
  import { onMount } from "svelte";

  let {
    isActive = false,
  }: {
    isActive?: boolean;
  } = $props();

  type IslandStep = {
    id: "trigger" | "discover" | "simulate" | "approve";
    stepLabel: string;
    islandName: string;
    title: string;
    description: string;
    tools: string[];
    offsetClass: string;
  };

  const islands: IslandStep[] = [
    {
      id: "trigger",
      stepLabel: "Pulau 01",
      islandName: "Pemicu Masuk",
      title: "Baca cuaca & maklumat",
      description:
        "Peringatan gelombang BMKG dicek otomatis tiap jam, atau surat penutupan KSOP dibaca dan dikonfirmasi operator.",
      tools: ["read_notice"],
      offsetClass: "lg:mt-8",
    },
    {
      id: "discover",
      stepLabel: "Pulau 02",
      islandName: "Cari Opsi",
      title: "Petakan trip & armada",
      description:
        "Agen mencari trip terdampak 72 jam ke depan, jendela cuaca reda, kapal kosong, dan rute alternatif milik operator.",
      tools: ["find_affected_trips", "check_spare_vessels"],
      offsetClass: "lg:mt-0",
    },
    {
      id: "simulate",
      stepLabel: "Pulau 03",
      islandName: "Hitung Kas",
      title: "Simulasi dihitung kode",
      description:
        "Refund, voucher, dan tiga skenario respons peserta dihitung murni oleh kode biasa agar angka tidak dikarang AI.",
      tools: ["simulate_cash"],
      offsetClass: "lg:mt-10",
    },
    {
      id: "approve",
      stepLabel: "Pulau 04",
      islandName: "Keputusan",
      title: "Persetujuan di Owner",
      description:
        "Usulan dan alasan tiap langkah diajukan ke Owner dengan nominal terkunci. Jika macet, kasus dialihkan ke manusia.",
      tools: ["submit_for_approval"],
      offsetClass: "lg:mt-2",
    },
  ];

  let sectionEl: HTMLElement | undefined = $state();
  let observedVisible = $state(false);
  let activeIsland = $state(0);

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
      { threshold: 0.16 },
    );

    observer.observe(sectionEl);
    return () => observer.disconnect();
  });
</script>

<section
  bind:this={sectionEl}
  id="cara-kerja"
  aria-labelledby="agent-flow-heading"
  class={[
    "agent-scene relative z-30 flex min-h-dvh flex-col justify-center overflow-hidden bg-[#FAF7F0] px-5 py-14 sm:px-8 sm:py-16 lg:px-12 lg:py-12",
    isVisible && "is-visible",
  ]}
>
  <!-- Garis pemisah tipis antara Scene 2 dan Scene 3 -->
  <div
    class="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-[#DDD5C7] to-transparent"
    aria-hidden="true"
  ></div>

  <div class="relative mx-auto w-full max-w-[1160px]">
    <!-- Header Scene 3 -->
    <header class="scene-reveal max-w-[600px]" style="--delay: 0ms;">
      <p
        class="inline-flex items-center gap-2 text-[11.5px] font-semibold tracking-[0.14em] text-[#176B73] uppercase"
      >
        <svg
          class="h-3.5 w-3.5 shrink-0"
          viewBox="0 0 16 16"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <circle cx="8" cy="8" r="6" />
          <path d="m10.6 5.4-1.5 3.7-3.7 1.5 1.5-3.7 3.7-1.5Z" />
        </svg>
        <span>Cara kerja AI Agent</span>
      </p>

      <h2
        id="agent-flow-heading"
        class="mt-3 font-display text-[2rem] leading-[1.1] tracking-[-0.02em] text-[#102A3A] sm:text-[2.55rem] lg:text-[2.85rem]"
      >
        <span class="font-bold">AI mengusulkan.</span>
        <span class="font-medium italic text-[#16515D]">
          Manusia memutuskan.
        </span>
      </h2>
    </header>

    <!-- Kanvas Peta Pelayaran Antar-Pulau -->
    <div
      class="map-canvas scene-reveal relative mt-8 overflow-hidden rounded-[24px] border border-[#E4DDD0] bg-[#F5F1E7] p-5 sm:p-7 lg:mt-9 lg:px-8 lg:py-8"
      style="--delay: 110ms;"
    >
      <!-- Kisi koordinat laut sangat halus -->
      <div
        class="map-grid pointer-events-none absolute inset-0"
        aria-hidden="true"
      ></div>

      <!-- Kompas bahari minimalis di pojok kanan atas peta -->
      <div
        class="pointer-events-none absolute top-4 right-5 hidden items-center gap-2 text-[10.5px] font-medium tracking-[0.12em] text-[#6B818B] uppercase sm:flex"
        aria-hidden="true"
      >
        <span>Rute Agen</span>
        <svg
          class="compass-rose h-7 w-7 text-[#176B73]/55"
          viewBox="0 0 32 32"
          fill="none"
          stroke="currentColor"
          stroke-width="1.2"
        >
          <circle cx="16" cy="16" r="12" stroke-dasharray="2 2.5" />
          <path d="M16 4v4M16 24v4M4 16h4M24 16h4" />
          <path
            d="M16 9.5 18.2 16 16 22.5 13.8 16 16 9.5Z"
            fill="currentColor"
            fill-opacity="0.18"
          />
        </svg>
      </div>

      <!-- Lapisan SVG Peta Pulau & Jalur Pelayaran (Desktop) -->
      <svg
        class="pointer-events-none absolute inset-0 hidden h-full w-full lg:block"
        viewBox="0 0 1120 380"
        preserveAspectRatio="none"
        fill="none"
        aria-hidden="true"
      >
        <!-- Kontur 4 pulau organik bernuansa peta bahari -->
        <path
          d="M52 248c-14-36 10-86 58-100 42-12 96-2 124 26 24 24 32 70 8 104-28 38-94 46-142 26-26-10-40-34-48-56Z"
          fill="#E5EFEA"
          stroke="#CFE1DA"
          stroke-width="1.2"
        />
        <path
          d="M326 116c-12-30 14-66 56-74 44-8 102 6 126 36 22 26 18 68-12 92-32 26-98 28-136 6-20-12-28-40-34-60Z"
          fill="#E5EFEA"
          stroke="#CFE1DA"
          stroke-width="1.2"
        />
        <path
          d="M604 256c-14-34 12-78 58-92 48-14 106-2 132 28 24 28 20 76-12 100-34 26-102 30-144 8-18-10-26-26-34-44Z"
          fill="#E5EFEA"
          stroke="#CFE1DA"
          stroke-width="1.2"
        />
        <path
          d="M876 130c-12-32 16-70 60-78 44-8 98 8 122 38 22 28 16 74-16 96-34 24-96 24-134 2-18-10-26-36-32-58Z"
          fill="#E5EFEA"
          stroke="#CFE1DA"
          stroke-width="1.2"
        />

        <!-- Garis kontur pantai tipis di dalam pulau -->
        <path
          d="M78 240c-8-22 10-54 42-62 30-8 66 2 84 22 14 16 14 44-4 64-20 22-66 26-96 12-14-6-22-22-26-36Z"
          stroke="#BFD6CE"
          stroke-width="1"
          stroke-dasharray="3 4"
        />
        <path
          d="M634 248c-8-22 12-50 42-58 32-8 70 2 86 22 14 18 10 46-10 62-22 18-68 20-94 6-12-6-20-18-24-32Z"
          stroke="#BFD6CE"
          stroke-width="1"
          stroke-dasharray="3 4"
        />

        <!-- Jalur pelayaran dasar -->
        <path
          id="seashift-route-path"
          class="route-line-base"
          d="M150 202 C 250 185, 290 108, 412 114 C 520 120, 560 228, 692 222 C 804 216, 845 128, 968 128"
          stroke="#176B73"
          stroke-opacity="0.24"
          stroke-width="2"
          stroke-dasharray="6 6"
        />

        <!-- Jalur pelayaran animasi arus -->
        <path
          class="route-line-flow"
          d="M150 202 C 250 185, 290 108, 412 114 C 520 120, 560 228, 692 222 C 804 216, 845 128, 968 128"
          stroke="#176B73"
          stroke-opacity="0.72"
          stroke-width="2.2"
          stroke-linecap="round"
          stroke-dasharray="8 14"
        />

        <!-- Penanda kapal kecil yang menyusuri jalur antar-pulau -->
        <g class="route-vessel" opacity="0.92">
          <circle r="4.5" fill="#176B73" />
          <circle r="9" fill="#176B73" fill-opacity="0.16" />
          <animateMotion
            dur="11s"
            repeatCount="indefinite"
            rotate="auto"
            path="M150 202 C 250 185, 290 108, 412 114 C 520 120, 560 228, 692 222 C 804 216, 845 128, 968 128"
          />
        </g>

        <!-- Titik koordinat pelabuhan di tiap pulau -->
        <circle cx="150" cy="202" r="4" fill="#176B73" />
        <circle cx="412" cy="114" r="4" fill="#176B73" />
        <circle cx="692" cy="222" r="4" fill="#176B73" />
        <circle cx="968" cy="128" r="4" fill="#176B73" />
      </svg>

      <!-- Garis rute vertikal untuk layar mobile/tablet -->
      <div
        class="pointer-events-none absolute top-10 bottom-10 left-[31px] w-px border-l-2 border-dashed border-[#176B73]/30 lg:hidden"
        aria-hidden="true"
      ></div>

      <!-- 4 Kartu Pulau (Zig-zag di desktop mengikuti rute peta, vertikal di mobile) -->
      <div
        class="relative z-10 grid grid-cols-1 gap-4 lg:grid-cols-4 lg:items-start lg:gap-5"
      >
        {#each islands as island, index (island.id)}
          <button
            type="button"
            onmouseenter={() => (activeIsland = index)}
            onclick={() => (activeIsland = index)}
            aria-pressed={activeIsland === index}
            class={[
              "island-card scene-reveal group relative ml-7 flex w-[calc(100%-1.75rem)] cursor-pointer flex-col rounded-[18px] border bg-[#FFFDF9]/95 p-5 text-left transition-[transform,border-color,box-shadow,background-color] duration-300 lg:ml-0 lg:w-full",
              island.offsetClass,
              activeIsland === index
                ? "border-[#176B73]/55 bg-[#FFFDF9] shadow-[0_14px_30px_-18px_rgba(16,42,58,0.28)]"
                : "border-[#E5DDD0] hover:border-[#BED5CE]",
            ]}
            style={`--delay: ${180 + index * 95}ms;`}
          >
            <!-- Pin koordinat mobile di garis vertikal -->
            <span
              class={[
                "absolute top-6 -left-[34px] h-3.5 w-3.5 rounded-full border-2 border-[#F5F1E7] transition-colors lg:hidden",
                activeIsland === index ? "bg-[#176B73]" : "bg-[#8FA9A7]",
              ]}
              aria-hidden="true"
            ></span>

            <!-- Baris atas: pin pulau + ikon tahap -->
            <div class="flex w-full items-center justify-between gap-2">
              <div class="inline-flex items-center gap-2">
                <span
                  class={[
                    "pin-dot relative inline-flex h-2.5 w-2.5 rounded-full",
                    activeIsland === index
                      ? "bg-[#176B73] is-pinging"
                      : "bg-[#7B9A9A]",
                  ]}
                  aria-hidden="true"
                ></span>
                <span
                  class="text-[11px] font-semibold tracking-[0.12em] text-[#176B73] uppercase"
                >
                  {island.stepLabel} · {island.islandName}
                </span>
              </div>

              <span
                class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-[#EAF3F0] text-[#176B73]"
                aria-hidden="true"
              >
                {#if island.id === "trigger"}
                  <svg
                    class="h-4 w-4"
                    viewBox="0 0 20 20"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.65"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path d="M2.5 11.5c2-1.8 4-1.8 6 0s4 1.8 6 0 3-1.2 3-1.2" />
                    <path d="M2.5 15c2-1.8 4-1.8 6 0s4 1.8 6 0 3-1.2 3-1.2" />
                    <path d="M10 3.5v4" />
                    <path d="M7.5 6 10 8.2 12.5 6" />
                  </svg>
                {:else if island.id === "discover"}
                  <svg
                    class="h-4 w-4"
                    viewBox="0 0 20 20"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.65"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <circle cx="9" cy="9" r="5.5" />
                    <path d="m13.2 13.2 3.8 3.8" />
                    <path d="M9 6.5v5" />
                    <path d="M6.5 9h5" />
                  </svg>
                {:else if island.id === "simulate"}
                  <svg
                    class="h-4 w-4"
                    viewBox="0 0 20 20"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.65"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <rect x="3.5" y="3" width="13" height="14" rx="2" />
                    <path d="M6.5 6.5h7" />
                    <path d="M6.5 10.5h2.5" />
                    <path d="M11 10.5h2.5" />
                    <path d="M6.5 13.5h7" />
                  </svg>
                {:else}
                  <svg
                    class="h-4 w-4"
                    viewBox="0 0 20 20"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.65"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  >
                    <path
                      d="M10 2.8 16 5.2v4.6c0 3.7-2.5 6.7-6 7.8-3.5-1.1-6-4.1-6-7.8V5.2L10 2.8Z"
                    />
                    <path d="m7.3 10.2 1.8 1.8 3.6-3.8" />
                  </svg>
                {/if}
              </span>
            </div>

            <span
              class="mt-3 block text-[15.5px] font-semibold leading-[1.3] tracking-[-0.01em] text-[#102A3A]"
            >
              {island.title}
            </span>

            <span class="mt-2 block text-[13.5px] leading-[1.6] text-[#4E646F]">
              {island.description}
            </span>

            <!-- Nama alat (fungsi kode) yang dipanggil agen di tahap ini -->
            <span class="mt-3.5 flex w-full flex-wrap gap-1.5 border-t border-[#EFE9DD] pt-3">
              {#each island.tools as tool (tool)}
                <code
                  class="rounded-md bg-[#EEF5F2] px-2 py-0.5 font-mono text-[11px] font-medium text-[#16515D]"
                >
                  {tool}
                </code>
              {/each}
            </span>
          </button>
        {/each}
      </div>
    </div>
  </div>
</section>

<style>
  .map-grid {
    background-image:
      linear-gradient(to right, rgba(23, 107, 115, 0.06) 1px, transparent 1px),
      linear-gradient(to bottom, rgba(23, 107, 115, 0.06) 1px, transparent 1px);
    background-size: 48px 48px;
  }

  .map-canvas {
    box-shadow: 0 14px 36px -24px rgba(16, 42, 58, 0.16);
  }

  .island-card:hover {
    transform: translateY(-2px);
  }

  /* Animasi arus laut pada jalur pelayaran antar-pulau */
  .route-line-flow {
    animation: routeFlow 18s linear infinite;
  }

  @keyframes routeFlow {
    from {
      stroke-dashoffset: 0;
    }
    to {
      stroke-dashoffset: -220;
    }
  }

  /* Denyut halus pada pin pulau yang sedang aktif */
  .pin-dot.is-pinging::after {
    content: "";
    position: absolute;
    inset: -4px;
    border-radius: 9999px;
    border: 1.5px solid rgba(23, 107, 115, 0.45);
    animation: pinPulse 2.4s cubic-bezier(0.16, 1, 0.3, 1) infinite;
  }

  @keyframes pinPulse {
    0% {
      transform: scale(0.8);
      opacity: 0.75;
    }
    100% {
      transform: scale(1.9);
      opacity: 0;
    }
  }

  /* Transisi masuk Scene 3 */
  .scene-reveal {
    opacity: 0;
    transform: translateY(20px);
    filter: blur(4px);
    transition:
      opacity 660ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
      transform 740ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
      filter 660ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms);
    will-change: opacity, transform, filter;
  }

  .agent-scene.is-visible .scene-reveal {
    opacity: 1;
    transform: translateY(0);
    filter: blur(0);
  }

  .agent-scene.is-visible .island-card {
    transition:
      opacity 660ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
      transform 260ms cubic-bezier(0.16, 1, 0.3, 1),
      filter 660ms cubic-bezier(0.16, 1, 0.3, 1) var(--delay, 0ms),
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

    .route-line-flow,
    .pin-dot.is-pinging::after {
      animation: none;
    }

    .route-vessel {
      display: none;
    }

    .island-card:hover {
      transform: none;
    }
  }
</style>
