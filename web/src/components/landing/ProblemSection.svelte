<!--
  ProblemSection.svelte
  Scene 2 pada Landing Page: memaparkan permasalahan nyata operator open trip bahari
  saat cuaca buruk atau penutupan pelayaran terjadi mendadak.
  Panorama badai menyambung laut gelap di Hero, lalu berakhir di pantai krem tempat daftar masalah.
-->
<script lang="ts">
  type ProblemItem = {
    title: string;
    description: string;
  };

  const problems: ProblemItem[] = [
    {
      title: "Data tersebar di banyak tempat",
      description:
        "Peringatan BMKG dicek manual, jadwal trip di spreadsheet, kapal kosong di ingatan owner, dan jawaban peserta menumpuk di WhatsApp.",
    },
    {
      title: "Hitungan refund rawan meleset",
      description:
        "Menghitung refund, voucher, dan biaya vendor seperti dermaga atau katering di Excel saat situasi genting mudah berujung rugi atau komplain.",
    },
    {
      title: "Rekap peserta tanpa jejak rapi",
      description:
        "Lima trip saja bisa memicu seratus percakapan WhatsApp. Persetujuan owner lewat chat membuat status keputusan dan refund sulit dilacak.",
    },
  ];
</script>

<section id="masalah" aria-labelledby="problem-heading" class="masalah">
  <!-- Anchor kompatibilitas untuk tautan lama #tentang-kami -->
  <div id="tentang-kami" class="pointer-events-none absolute -top-2"></div>

  <div class="panorama">
    <img src="/images/landing-badai.webp" alt="" fetchpriority="low" decoding="async" />
    <h2 id="problem-heading">
      <span class="tegas">Badai datang H-1.</span>
      <span class="miring">Semua masih serba manual.</span>
    </h2>
  </div>

  <ul class="daftar">
    {#each problems as item, index (item.title)}
      <li style={`--urut: ${index}`}>
        <h3>{item.title}</h3>
        <p>{item.description}</p>
      </li>
    {/each}
  </ul>

  <blockquote>
    Penjadwalan ulang bukan gagal karena badainya, tetapi karena keputusan,
    hitungan uang, dan pilihan peserta tidak tertata dalam satu alur.
  </blockquote>
</section>

<style>
  .masalah {
    --tepi: clamp(20px, 3vw, 48px);
    position: relative; display: flex; min-height: 100dvh; flex-direction: column; background: #FAF7F0; color: #102A3A;
  }
  .panorama { position: relative; height: 500px; flex: 1 0 auto; overflow: hidden; }
  .panorama img { position: absolute; inset: 0; width: 100%; height: 100%; max-width: none; object-fit: cover; object-position: 71% 100%; }
  /* Gerak mengikuti gulir: ombak turun menyapu pantai, daftar menyusul naik */
  .panorama img, h2 { translate: 0 calc((1 - var(--masuk, 1)) * -6vh); will-change: translate; }
  /* Muka badai: gelapnya mendahului panorama dan melebur ke Hero */
  .masalah::before {
    content: ""; position: absolute; inset: auto 0 100%; height: 34vh; pointer-events: none;
    background: linear-gradient(to bottom, transparent, #0E2938); opacity: min(1, var(--masuk, 0) * 4);
  }
  .daftar li { translate: 0 calc((1 - var(--masuk, 1)) * (40px + var(--urut) * 36px)); }
  h2 {
    position: relative; padding: 48px var(--tepi) 0; color: #FAF7F0;
    font-family: var(--font-display); font-size: clamp(2.3rem, 5.4vw, 5rem); line-height: 1.06; letter-spacing: -0.025em; text-wrap: balance;
  }
  h2 span { display: block; }
  .tegas { font-weight: 700; }
  .miring { font-weight: 500; font-style: italic; color: #F4D5A4; }
  .daftar { display: grid; gap: 28px; padding: 12px var(--tepi) 0; }
  h3 { font-family: var(--font-display); font-size: 1.45rem; font-weight: 700; line-height: 1.2; letter-spacing: -0.01em; text-wrap: balance; }
  .daftar p { margin-top: 10px; max-width: 52ch; font-size: 16px; line-height: 1.6; color: #34505E; text-wrap: pretty; }
  blockquote {
    max-width: 62ch; padding: 36px var(--tepi) 48px; box-sizing: content-box;
    font-family: var(--font-display); font-size: 1.2rem; font-style: italic; font-weight: 500; line-height: 1.45; color: #16515D; text-wrap: pretty;
  }
  @media (max-width: 899px) {
    blockquote { box-sizing: border-box; }
  }
  @media (min-width: 900px) {
    .panorama { height: clamp(330px, 54dvh, 46vw); }
    h2 { padding-top: clamp(28px, 6dvh, 64px); font-size: min(4.8vw, 9dvh, 5rem); }
    .daftar { grid-template-columns: repeat(3, 1fr); gap: clamp(32px, 4vw, 72px); padding-top: 8px; }
    blockquote { padding-block: clamp(20px, 3.6dvh, 40px) clamp(24px, 4.5dvh, 48px); }
  }
</style>
