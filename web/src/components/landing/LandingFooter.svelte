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
  class="relative z-30 w-full shrink-0 snap-end border-t border-[#1A394A] bg-[#0E2938] text-[#FAF7F0]"
>
  <div class="mx-auto w-full max-w-[1160px] px-5 py-12 sm:px-8 lg:px-12 lg:py-14">
    <div
      class="flex flex-col justify-between gap-10 md:flex-row md:items-start"
    >
      <!-- Identitas Seashift -->
      <div class="max-w-[400px]">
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
            width="32"
            height="32"
            decoding="async"
            class="h-8 w-8 shrink-0 object-contain"
          />
          <span class="text-[17px] font-bold tracking-tight text-[#FAF7F0]">
            Seashift
          </span>
        </a>

        <p class="mt-4 text-[13.5px] leading-[1.68] text-[#A2B9C2]">
          Penjadwalan ulang trip bahari berbasis peringatan BMKG dan Maklumat
          KSOP. Agen menyusun opsi beserta simulasi kas, keputusan tetap di
          pemilik usaha.
        </p>
      </div>

      <!-- Kolom Tautan Nyata -->
      <div class="grid grid-cols-2 gap-10 sm:gap-14">
        <div>
          <h3
            class="text-[11px] font-semibold tracking-[0.14em] text-[#7DA4B0] uppercase"
          >
            Halaman
          </h3>
          <ul class="mt-3.5 space-y-2.5 text-[13.5px] text-[#D7E3E8]">
            <li>
              <button
                type="button"
                onclick={() => onSelectScene?.(0)}
                class="cursor-pointer transition-colors hover:text-[#FAF7F0]"
              >
                Beranda
              </button>
            </li>
            <li>
              <button
                type="button"
                onclick={() => onSelectScene?.(1)}
                class="cursor-pointer transition-colors hover:text-[#FAF7F0]"
              >
                Masalah
              </button>
            </li>
            <li>
              <button
                type="button"
                onclick={() => onSelectScene?.(2)}
                class="cursor-pointer transition-colors hover:text-[#FAF7F0]"
              >
                Cara Kerja AI
              </button>
            </li>
          </ul>
        </div>

        <div>
          <h3
            class="text-[11px] font-semibold tracking-[0.14em] text-[#7DA4B0] uppercase"
          >
            Akun Operator
          </h3>
          <ul class="mt-3.5 space-y-2.5 text-[13.5px] text-[#D7E3E8]">
            <li>
              <a
                href="/masuk"
                onclick={(event) => handleRoute(event, "/masuk")}
                class="transition-colors hover:text-[#FAF7F0]"
              >
                Masuk
              </a>
            </li>
            <li>
              <a
                href="/daftar"
                onclick={(event) => handleRoute(event, "/daftar")}
                class="transition-colors hover:text-[#FAF7F0]"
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
      class="mt-10 flex flex-col gap-2 border-t border-[#1B3B4D] pt-6 text-[12.5px] text-[#7E9BA6] sm:flex-row sm:items-center sm:justify-between"
    >
      <p>&copy; 2026 Seashift</p>
      <p>Tech League 2026 · GDGoC IPB</p>
    </div>
  </div>
</footer>
