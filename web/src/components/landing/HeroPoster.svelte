<!--
  HeroPoster.svelte
  Hero landing bergaya poster cetak, kapal di tengah cakrawala dan
  judul terpusat di atas matahari. Berisi menu, tombol "Masuk", "Daftar", "Coba demo",
  dan tautan gulir ke bagian Masalah.
-->
<script lang="ts">
  import { ApiError } from "../../lib/api/client";
  import { authStore } from "../../lib/stores/auth.svelte";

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

  let demoLoading = $state(false);
  let demoError = $state("");

  async function openDemo() {
    if (demoLoading) return;
    demoLoading = true;
    demoError = "";
    try {
      await authStore.signInDemo();
      onNavigate?.("/dashboard");
    } catch (error) {
      demoError =
        error instanceof ApiError && error.code === "demo_account_missing"
          ? "Demo belum tersedia saat ini."
          : "Demo gagal dibuka. Periksa koneksi, lalu coba lagi.";
    } finally {
      demoLoading = false;
    }
  }
</script>

<div class="poster">
  <!-- Ilustrasi: langit, matahari, dan adegan laut -->
  <div class="seni" aria-hidden="true">
    <div class="langit"></div>
    <div class="surya"></div>
    <img class="adegan" src="/images/hero-poster.webp" alt="" fetchpriority="high" decoding="async" />
  </div>

  <header class="bilah">
    <a href="/" onclick={(event) => handleRoute(event, "/")} class="merek" aria-label="Beranda Seashift">
      <img src="/images/logo-seashift.png" alt="" width="40" height="40" decoding="async" />
      <span>Seashift</span>
    </a>
    <nav class="menu" aria-label="Bagian halaman">
      <button type="button" aria-current="true" onclick={() => onSelectScene?.(0)}>Beranda</button>
      <button type="button" onclick={() => onSelectScene?.(1)}>Masalah</button>
      <button type="button" onclick={() => onSelectScene?.(2)}>Cara kerja</button>
    </nav>
    <div class="akun">
      <a href="/masuk" onclick={(event) => handleRoute(event, "/masuk")}>Masuk</a>
      <a href="/daftar" onclick={(event) => handleRoute(event, "/daftar")} class="akun-daftar">
        Daftar
        <svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="14" cy="14" r="12.5" />
          <path d="M9 14h10M15.5 10.5 19 14l-3.5 3.5" />
        </svg>
      </a>
    </div>
  </header>

  <h1 id="hero-heading" class="judul">
    <span class="tegas">Menyeberang,</span>
    <span class="miring"><span>menjemput</span> <span>liburan.</span></span>
  </h1>

  <div class="isi">
    {#if demoError}
      <p class="uraian" role="alert">{demoError}</p>
    {:else}
      <p class="uraian">
        Awali liburan bersama Seashift dan jelajahi pulau-pulau Indonesia dengan
        kapal cepat.
      </p>
    {/if}
    <div class="aksi">
      <button type="button" class="demo" aria-disabled={demoLoading} aria-busy={demoLoading} onclick={openDemo}>
        {demoLoading ? "Membuka demo…" : "Coba demo"}
      </button>
      <button type="button" class="panduan" onclick={() => onSelectScene?.(1)}>Panduan sebelum berangkat</button>
    </div>
  </div>
</div>

<style>
  .poster {
    --tepi: clamp(20px, 3vw, 48px);
    --lebar: max(190vw, 80dvh);
    --puncak: calc(var(--lebar) * 0.47);
    --huruf: min(12.4vw, 9dvh);
    /* Di layar pendek, ilustrasi digeser ke bawah agar tidak menabrak teks (tinggi teks ≈ 3,15 × huruf + --sisa) */
    --sisa: 245px;
    --turun: min(0px, 100dvh - var(--puncak) - 3.15 * var(--huruf) - var(--sisa));
    position: absolute; inset: 0; overflow: hidden; background: #FAF7F0; color: #102A3A;
    display: flex; flex-direction: column; padding: 0 var(--tepi); text-align: center;
  }
  .seni, .langit, .surya, .adegan { position: absolute; }
  .seni { inset: 0; pointer-events: none; }
  .surya { aspect-ratio: 1; border-radius: 50%; background: #FFF0D0; animation: surya-terbit 1600ms cubic-bezier(0.16, 1, 0.3, 1) both; }
  .adegan { max-width: none; }
  /* Saat digulir, matahari tenggelam lebih cepat daripada laut */
  .surya { translate: 0 calc(var(--keluar, 0) * 34vh); will-change: translate; }

  /* Bilah atas */
  .bilah {
    position: relative; z-index: 2; display: flex; align-items: center; justify-content: space-between;
    padding-top: 20px;
  }
  .merek { display: inline-flex; align-items: center; gap: 10px; font-size: 18px; font-weight: 700; letter-spacing: -0.02em; }
  .merek img { width: 36px; height: 36px; object-fit: contain; }
  .menu { display: none; }
  .akun { display: flex; font-size: 14px; font-weight: 600; }
  .akun a { display: inline-flex; align-items: center; gap: 12px; min-height: 48px; padding: 0 16px; background: #FAF7F0; transition: background-color 200ms; }
  .akun a:hover { background: #E4DDD0; }
  .akun .akun-daftar { background: #176B73; color: #FAF7F0; }
  .akun .akun-daftar:hover { background: #16515D; }
  .akun svg { display: none; width: 28px; height: 28px; transition: transform 300ms cubic-bezier(0.16, 1, 0.3, 1); }
  .akun-daftar:hover svg { transform: translateX(3px); }

  /* Teks */
  .judul {
    position: relative; z-index: 1; margin-top: clamp(20px, 4.5dvh, 40px);
    font-family: var(--font-display); font-size: var(--huruf); line-height: 1.04; letter-spacing: -0.025em;
  }
  .judul span { display: block; }
  .tegas { font-weight: 700; }
  .miring { font-weight: 500; font-style: italic; color: #16515D; }
  .isi { position: relative; z-index: 1; margin-top: clamp(12px, 2.4dvh, 28px); display: grid; gap: clamp(12px, 2.2dvh, 28px); justify-items: center; }
  .uraian { max-width: 34ch; font-size: 16px; line-height: 1.55; color: #34505E; text-wrap: pretty; }
  .aksi { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 8px 12px; }
  .aksi button { min-height: 48px; font-size: 14px; font-weight: 600; cursor: pointer; }
  .demo { padding: 0 clamp(18px, 5.4vw, 24px); background: #102A3A; color: #FAF7F0; transition: background-color 200ms; }
  .demo:hover { background: #176B73; }
  .aksi .demo[aria-disabled="true"] { opacity: 0.75; cursor: progress; }
  .panduan { text-decoration: underline; text-decoration-color: #7DA4B0; text-underline-offset: 5px; transition: text-decoration-color 200ms; }
  .panduan:hover { text-decoration-color: currentColor; }

  /* Letak ilustrasi: kapal di tengah cakrawala */
  .langit { inset: 34% 0 0; background: linear-gradient(to bottom, transparent, #F4D5A4 40%); }
  .adegan { width: var(--lebar); left: calc(50% - var(--lebar) / 2); bottom: var(--turun); }
  .surya { width: 78vw; left: 11vw; bottom: calc(var(--lebar) * 0.27 + var(--turun)); }

  /* Deskripsi jadi tiga baris dan tombol turun ke baris baru */
  @media (max-width: 374px) {
    .poster { --sisa: 335px; }
  }
  @media (min-width: 900px) {
    .poster { --huruf: min(7vw, 13dvh, 6rem); --lebar: max(100vw, 160dvh); }
    .bilah { display: grid; grid-template-columns: 1fr auto 1fr; padding-top: 24px; }
    .merek img { width: 40px; height: 40px; }
    .menu { display: flex; gap: clamp(20px, 3vw, 44px); }
    .menu button { position: relative; min-height: 48px; font-size: 14px; font-weight: 600; cursor: pointer; transition: color 200ms; }
    .menu button:hover { color: #176B73; }
    .menu button::after { content: ""; position: absolute; bottom: 5px; left: 50%; width: 6px; height: 6px; margin-left: -3px; border-radius: 50%; background: currentColor; opacity: 0; transition: opacity 200ms; }
    .menu button[aria-current]::after, .menu button:hover::after { opacity: 1; }
    .akun { justify-self: end; }
    .akun a { min-height: 56px; padding: 0 20px; }
    .akun svg { display: block; }

    .judul { line-height: 1; margin-top: clamp(12px, 3.5dvh, 40px); }
    .miring span { display: inline; }
    .langit { inset: 0; background: radial-gradient(70vw 60dvh at 50% 62%, #F2CE98 0, #F6DDB4 45%, transparent 100%); }
    .adegan { top: calc(56dvh - var(--lebar) * 0.185); bottom: auto; }
    .surya { width: 78dvh; left: calc(50% - 39dvh); top: 14dvh; bottom: auto; }
    .seni::after { content: ""; position: absolute; inset: 74dvh 0 0; background: linear-gradient(to bottom, transparent, rgb(18 59 74 / 0.9) 50%, #0E2938 85%); }
    .isi { margin: auto 0 32px; grid-template-columns: 1fr auto; align-items: center; text-align: left; color: #FAF7F0; }
    .uraian { font-size: 18px; justify-self: start; max-width: 44ch; color: #E9EEEA; }
    .aksi { flex-direction: row-reverse; }
    .demo { background: #FAF7F0; color: #102A3A; }
    .demo:hover { background: #E4DDD0; }
    .isi button:focus-visible { outline-color: #FAF7F0; }
  }

  @keyframes surya-terbit {
    from { transform: translateY(16%); }
    to { transform: none; }
  }
  @media (prefers-reduced-motion: reduce) {
    .surya { animation: none; }
  }
</style>
