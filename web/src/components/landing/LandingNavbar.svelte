<!--
  LandingNavbar.svelte
  Navbar mengambang di bagian atas Landing Page dengan sudut bulat 20px.
  Hanya menampilkan logo dan nama website "Seashift".
-->
<script lang="ts">
  let {
    onNavigate,
  }: {
    onNavigate?: (path: string) => void;
  } = $props();

  // Menangani klik logo agar berpindah halaman tanpa reload browser
  function handleClickLogo(event: MouseEvent) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate("/");
  }
</script>

<header class="relative z-20 w-full px-4 pt-4 sm:px-8 sm:pt-5 lg:px-12">
  <nav
    aria-label="Navigasi utama"
    class="mx-auto flex max-w-[1360px] items-center rounded-[20px] border border-white/70 bg-[#FAF7F0]/95 px-5 py-2.5 shadow-lg backdrop-blur-md"
  >
    <a
      href="/"
      onclick={handleClickLogo}
      class="inline-flex items-center gap-2.5 rounded-xl py-0.5 pr-1 text-[#102A3A] transition hover:opacity-80"
      aria-label="Beranda Seashift"
    >
      <!-- Gambar Logo Resmi Seashift -->
      <img
        src="/images/logo-seashift.png"
        alt=""
        width="36"
        height="36"
        decoding="async"
        class="h-9 w-9 shrink-0 object-contain"
      />

      <!-- Nama Website -->
      <span class="text-lg font-bold tracking-tight text-[#102A3A]">
        Seashift
      </span>
    </a>
  </nav>
</header>
