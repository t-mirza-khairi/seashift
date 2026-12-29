<!--
  HeroCard.svelte
  Isi hero halaman Landing Page, langsung di atas foto laut tanpa kartu.
  Judul berdiri di garis cakrawala dan memantul di permukaan air.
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

<div class="hero-open pantul">
  <div class="pantul-senja" aria-hidden="true"></div>
  <!-- Logo & nama website -->
  <a href="/" onclick={handleLogoClick} class="hero-logo" aria-label="Beranda Seashift">
    <img src="/images/logo-seashift.png" alt="" width="36" height="36" decoding="async" />
    <span>Seashift</span>
  </a>
  <!-- Judul berdiri tepat di garis cakrawala foto -->
  <h1 id="hero-heading" class="hero-title pantul-judul"><span class="kata-tegas">Menyeberang,</span> <span class="kata-miring">menjemput liburan.</span></h1>
  <!-- Pantulan judul di permukaan air -->
  <div class="pantul-air" aria-hidden="true"><div class="hero-title pantul-balik"><span class="kata-tegas">Menyeberang,</span> <span class="kata-miring">menjemput liburan.</span></div></div>
  <svg class="pantul-saring" width="0" height="0" aria-hidden="true">
    <filter id="riak-pantulan" x="-5%" y="-10%" width="110%" height="120%">
      <feTurbulence type="fractalNoise" baseFrequency="0.006 0.11" numOctaves="2" seed="7" />
      <feDisplacementMap in="SourceGraphic" scale="22" xChannelSelector="R" yChannelSelector="G" />
    </filter>
  </svg>
  <div class="pantul-bawah">
    <!-- Deskripsi singkat -->
    <p class="hero-desc">
      Awali liburan bersama Seashift dan jelajahi pulau-pulau Indonesia dengan
      kapal cepat.
    </p>
    <!-- Tombol aksi utama -->
    <div class="hero-actions">
      <a href="/daftar" onclick={(event) => handleRouteClick(event, "/daftar")} class="hero-btn hero-btn-utama">Daftar</a>
      <a href="/masuk" onclick={(event) => handleRouteClick(event, "/masuk")} class="hero-btn">Masuk</a>
      <button type="button" onclick={() => onDemo?.()} class="hero-btn">Coba demo</button>
    </div>
    <!-- Tautan gulir ke bagian bawah -->
    <a href="#tentang-kami" onclick={handleScrollNextClick} class="hero-guide">
      <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M6 2.25v7.5" />
        <path d="M3.25 7 6 9.75 8.75 7" />
      </svg>
      <span>Panduan sebelum berangkat</span>
    </a>
  </div>
</div>

<style>
  /* Teks duduk langsung di atas foto laut, tanpa kartu */
  .hero-open {
    --tepi: max(20px, calc((100vw - 1360px) / 2)); position: absolute; inset: 0; overflow: hidden; color: #FAF7F0;
  }
  .hero-logo {
    display: inline-flex; align-items: center; gap: 10px; width: fit-content; font-size: 18px; font-weight: 700; letter-spacing: -0.02em; transition: opacity 200ms;
  }
  .hero-logo:hover { opacity: 0.8; }
  .hero-logo img {
    width: 36px; height: 36px; object-fit: contain; filter: brightness(0) invert(1);
  }
  .hero-title { font-family: var(--font-display); letter-spacing: -0.02em; }
  .kata-tegas { font-weight: 700; }
  .kata-miring { font-weight: 500; font-style: italic; }
  .hero-desc {
    max-width: 38ch; font-size: 16px; line-height: 1.6; color: #E9EEEA; text-wrap: pretty;
  }
  .hero-actions { display: flex; flex-wrap: wrap; gap: 10px; }
  .hero-btn {
    display: inline-flex; align-items: center; justify-content: center; min-height: 46px; padding: 0 clamp(16px, 5.4vw, 24px); border: 1px solid rgb(250 247 240 / 0.6); border-radius: 999px; font-size: 14px; font-weight: 600; white-space: nowrap; cursor: pointer; transition: background-color 200ms, border-color 200ms, transform 200ms;
  }
  .hero-btn:hover { border-color: #FAF7F0; background: rgb(250 247 240 / 0.14); }
  .hero-btn:active { transform: scale(0.98); }
  .hero-btn-utama { border-color: #FAF7F0; background: #FAF7F0; color: #102A3A; }
  .hero-btn-utama:hover { background: #E4DDD0; }
  .hero-guide {
    display: inline-flex; align-items: center; gap: 8px; width: fit-content; min-height: 32px; font-size: 13px; font-weight: 500; color: #E9EEEA; text-underline-offset: 4px;
  }
  .hero-guide:hover { text-decoration: underline; }
  .hero-guide svg {
    width: 13px; height: 13px; transition: transform 300ms cubic-bezier(0.16, 1, 0.3, 1);
  }
  .hero-guide:hover svg { transform: translateY(3px); }
  .hero-open a:focus-visible, .hero-open button:focus-visible { outline-color: #FAF7F0; }
  /* Cakrawala ada di 32,8% tinggi foto; rumus ini mengikuti pemotongan object-cover */
  .pantul {
    --foto: max(100dvh, 56.25vw); --cakrawala: calc(50dvh - var(--foto) * 0.172);
  }
  .pantul .hero-logo {
    position: absolute; z-index: 2; top: 20px; left: var(--tepi);
  }
  .pantul-senja {
    position: absolute; inset: 0; pointer-events: none; opacity: 0.8; background: linear-gradient(to bottom, #0E2938 0, rgb(14 41 56 / 0.85) var(--cakrawala), rgb(14 41 56 / 0.5) 58%, #0E2938 88%);
  }
  .pantul-judul, .pantul-balik { font-size: min(10.4vw, 5.2rem); line-height: 1.12; }
  .pantul-judul span, .pantul-balik span { display: block; white-space: nowrap; }
  .pantul-judul {
    position: absolute; z-index: 1; left: var(--tepi); bottom: calc(100% - var(--cakrawala)); animation: judul-terbit 1400ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }
  .pantul-air {
    position: absolute; left: var(--tepi); top: var(--cakrawala); pointer-events: none; opacity: 0.55; transform-origin: top left; animation: pantulan-alun 5.5s ease-in-out infinite alternate;
  }
  .pantul-balik {
    transform: scaleY(-0.92); filter: url(#riak-pantulan); -webkit-mask-image: linear-gradient(to top, #000 10%, transparent 95%); mask-image: linear-gradient(to top, #000 10%, transparent 95%);
  }
  .pantul-saring { position: absolute; }
  .pantul-bawah {
    position: absolute; z-index: 1; left: var(--tepi); right: 20px; bottom: 20px; display: grid; gap: 16px;
  }
  /* Matikan animasi jika pengguna mengaktifkan mode hemat gerak */
  @media (prefers-reduced-motion: reduce) {
    .pantul-judul, .pantul-air { animation: none; }
  }
  @media (min-width: 900px) {
    .hero-open { --tepi: max(48px, calc((100vw - 1360px) / 2)); }
    .pantul-senja {
      background: linear-gradient(to bottom, #0E2938 0, rgb(14 41 56 / 0.8) var(--cakrawala), rgb(14 41 56 / 0.2) 56%, rgb(14 41 56 / 0.3) 70%, #0E2938 92%);
    }
    .pantul-judul, .pantul-balik { font-size: min(6vw, 5.6rem); white-space: nowrap; }
    .pantul-judul span, .pantul-balik span { display: inline; }
    .pantul-bawah {
      right: var(--tepi); bottom: 32px; grid-template-columns: minmax(0, 1fr) auto; align-items: end; column-gap: 48px; row-gap: 8px;
    }
    .pantul-bawah .hero-guide { grid-column: 1; }
    .pantul-bawah .hero-actions { flex-wrap: nowrap; }
  }
  @media (max-width: 639px) {
    .pantul-bawah { top: calc(var(--cakrawala) + 24vw); bottom: auto; }
  }
  @keyframes judul-terbit {
    from { transform: translateY(28%); filter: blur(6px); } to { transform: none; filter: none; }
  }
  @keyframes pantulan-alun {
    from { transform: skewX(-1.6deg) scaleY(0.96); } to { transform: skewX(1.6deg) scaleY(1.06); }
  }
</style>
