<!--
  LandingFooter.svelte
  Footer penutup Landing Page Seashift bernuansa laut malam (#0E2938),
  berisi identitas ringkas dan tautan navigasi yang seluruhnya aktif.
-->
<script lang="ts">
  let {
    onNavigate,
    onSelectScene,
  }: {
    onNavigate?: (path: string) => void;
    onSelectScene?: (index: number) => void;
  } = $props();

  function handleRoute(event: MouseEvent, path: string) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate(path);
  }
</script>

<footer
  class="relative z-30 w-full overflow-hidden bg-[#0E2938] text-[#FAF7F0]"
>
  <!-- Laut malam dari ilustrasi Hero -->
  <div class="laut" aria-hidden="true"></div>
  <div class="relative w-full px-[clamp(20px,3vw,48px)] pt-24 pb-10 lg:pt-32">
    <div
      class="flex flex-col justify-between gap-10 md:flex-row md:items-start"
    >
      <!-- Identitas Seashift -->
      <div class="max-w-[46ch]">
        <a
          href="/"
          onclick={(event) => {
            handleRoute(event, "/");
            onSelectScene?.(0);
          }}
          aria-label="Beranda Seashift"
          class="inline-flex cursor-pointer items-center gap-2.5 text-left transition-opacity hover:opacity-85"
        >
          <img
            src="/images/logo-seashift.png"
            alt=""
            width="40"
            height="40"
            decoding="async"
            class="h-10 w-10 shrink-0 object-contain brightness-0 invert"
          />
          <span class="font-display text-[1.9rem] leading-none font-bold tracking-tight text-[#FAF7F0]">
            Seashift
          </span>
        </a>

        <p class="mt-5 text-[15px] leading-[1.6] text-[#D7E3E8]">
          Penjadwalan ulang trip bahari berbasis peringatan BMKG dan Maklumat
          KSOP. Agen menyusun opsi beserta simulasi kas, keputusan tetap di
          pemilik usaha.
        </p>
      </div>

      <!-- Kolom Tautan Nyata -->
      <div class="grid shrink-0 grid-cols-2 gap-10 whitespace-nowrap sm:gap-14">
        <div>
          <h3
            class="font-display text-[1.15rem] font-medium text-[#F4D5A4] italic"
          >
            Halaman
          </h3>
          <ul class="mt-3 space-y-2.5 text-[15px] text-[#FAF7F0]">
            <li>
              <button
                type="button"
                onclick={() => onSelectScene?.(0)}
                class="cursor-pointer underline-offset-4 hover:underline"
              >
                Beranda
              </button>
            </li>
            <li>
              <button
                type="button"
                onclick={() => onSelectScene?.(1)}
                class="cursor-pointer underline-offset-4 hover:underline"
              >
                Masalah
              </button>
            </li>
            <li>
              <button
                type="button"
                onclick={() => onSelectScene?.(2)}
                class="cursor-pointer underline-offset-4 hover:underline"
              >
                Cara Kerja AI
              </button>
            </li>
          </ul>
        </div>

        <div>
          <h3
            class="font-display text-[1.15rem] font-medium text-[#F4D5A4] italic"
          >
            Akun Operator
          </h3>
          <ul class="mt-3 space-y-2.5 text-[15px] text-[#FAF7F0]">
            <li>
              <a
                href="/masuk"
                onclick={(event) => handleRoute(event, "/masuk")}
                class="underline-offset-4 hover:underline"
              >
                Masuk
              </a>
            </li>
            <li>
              <a
                href="/daftar"
                onclick={(event) => handleRoute(event, "/daftar")}
                class="underline-offset-4 hover:underline"
              >
                Daftar Operator
              </a>
            </li>
          </ul>
        </div>
      </div>
    </div>

    <!-- Baris bawah -->
    <div
      class="mt-14 flex flex-col gap-2 text-[13px] text-[#BFD6CE] sm:flex-row sm:items-center sm:justify-between"
    >
      <p>&copy; 2026 Seashift</p>
      <p>Tech League 2026 · GDGoC IPB</p>
    </div>
  </div>
</footer>

<style>
  .laut {
    position: absolute; inset: -80px 0 0;
    translate: 0 calc((1 - var(--masuk, 1)) * 80px); will-change: translate;
    background: linear-gradient(to bottom, rgb(14 41 56 / 0.1), rgb(14 41 56 / 0.88) 34%, #0E2938 80%), url("/images/hero-poster.webp") 50% 100% / max(170%, 3000px) auto;
  }
  footer :focus-visible { outline-color: #FAF7F0; }
</style>
