<!--
  AuthLayout.svelte
  Kerangka halaman Masuk, Daftar, dan Terima Undangan bernuansa laut badai dari landing.
  - Mobile (<1024px)  : kapal di tengah badai di atas, form di bawahnya.
  - Desktop (>=1024px): badai memenuhi layar, form di sisi kiri yang gelap.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import BrandLogo from "./BrandLogo.svelte";

  let {
    title,
    description,
    switchText,
    switchLabel,
    switchPath,
    onNavigate,
    children,
  }: {
    title: string;
    description: string;
    switchText: string;
    switchLabel: string;
    switchPath: string;
    onNavigate?: (path: string) => void;
    children: Snippet;
  } = $props();

  function handleSwitch(event: MouseEvent) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate(switchPath);
  }
</script>

<main class="auth">
  <div class="merek"><BrandLogo {onNavigate} /></div>

  <section class="lembar">
    <div class="kolom">
      <h1>{title}</h1>
      <p class="uraian">{description}</p>
      <div class="formulir">{@render children()}</div>
      <p class="pindah">
        {switchText}
        <a href={switchPath} onclick={handleSwitch}>{switchLabel}</a>
      </p>
    </div>
  </section>

  <aside class="poster">
    <img class="adegan" src="/images/landing-badai.webp" alt="" fetchpriority="high" decoding="async" />
    <p class="semboyan">
      <span class="tegas">Badai boleh datang,</span>
      <span class="miring">rencana sudah siap.</span>
    </p>
  </aside>
</main>

<style>
  .auth {
    --tepi: clamp(20px, 3vw, 48px);
    position: relative; display: flex; flex-direction: column; min-height: 100dvh;
    background: #0E2938; color: #FAF7F0;
  }
  .merek { position: absolute; z-index: 2; top: 20px; left: var(--tepi); }
  .merek :global(span) { color: #FAF7F0; }
  .merek :global(img) { filter: brightness(0) invert(1); }

  /* Pada gambar, pusat kapal di 69% lebar dan cakrawala di 28,75% lebar */
  .poster {
    --lebar: 280cqw;
    container-type: size; order: -1; position: relative; flex: 1 0 clamp(210px, 32dvh, 340px); overflow: hidden;
  }
  .poster::after { content: ""; position: absolute; inset: 60% 0 0; background: linear-gradient(to bottom, transparent, #0E2938); }
  .adegan {
    position: absolute; width: var(--lebar); max-width: none;
    left: calc(52cqw - var(--lebar) * 0.69); top: calc(72cqh - var(--lebar) * 0.2875);
  }
  .semboyan { display: none; }

  .lembar { position: relative; z-index: 1; display: flex; justify-content: center; padding: 28px var(--tepi) max(28px, env(safe-area-inset-bottom)); }
  .kolom { width: 100%; max-width: 420px; }
  h1 { font-family: var(--font-display); font-weight: 700; font-size: 44px; line-height: 1.04; letter-spacing: -0.025em; text-wrap: balance; }
  .uraian { margin-top: 10px; font-size: 16px; line-height: 1.55; color: #D7E3E8; text-wrap: pretty; }
  .formulir { margin-top: 24px; }
  .pindah { margin-top: 20px; font-size: 14px; color: #D7E3E8; }
  .pindah a {
    display: inline-block; padding: 12px 4px; font-weight: 600; color: #F4D5A4;
    text-decoration: underline; text-decoration-color: #7DA4B0; text-underline-offset: 5px; transition: text-decoration-color 200ms;
  }
  .pindah a:hover { text-decoration-color: currentColor; }

  /* Warna form untuk latar gelap */
  .formulir :global(a) { color: #F4D5A4; }
  .formulir :global(form > div > span) { color: #D7E3E8; }
  .formulir :global(form > button[type="button"]:hover) { background: #16515D; }
  .auth :global(:is(a, button):focus-visible) { outline-color: #FAF7F0; }
  /* Tombol mata berada di atas kolom putih */
  .formulir :global(form > div button:focus-visible) { outline-color: #176B73; outline-offset: -4px; }

  @media (min-width: 1024px) {
    .auth { justify-content: center; }
    .merek { top: 24px; }
    .lembar { justify-content: flex-start; padding: 96px var(--tepi) 40px clamp(48px, 8vw, 150px); }
    h1 { font-size: 56px; line-height: 1; }
    .poster { --lebar: max(100cqw, 258cqh); position: fixed; inset: 0; }
    .poster::after { inset: 0; background: linear-gradient(to right, #0E2938 34%, transparent 62%); }
    .adegan { left: min(0px, 72cqw - var(--lebar) * 0.69); top: 0; }
    .semboyan {
      display: block; position: relative; z-index: 1; margin: clamp(28px, 7cqh, 72px) 0 0 max(38cqw, 540px); text-align: center;
      font-family: var(--font-display); font-size: min(5.2cqw, 10cqh); line-height: 1.04; letter-spacing: -0.025em;
    }
    .semboyan span { display: block; }
    .tegas { font-weight: 700; }
    .miring { font-weight: 500; font-style: italic; color: #F4D5A4; }
  }
</style>
