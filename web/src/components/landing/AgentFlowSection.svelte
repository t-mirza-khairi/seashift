<!--
  AgentFlowSection.svelte
  Scene 3 pada Landing Page: menjelaskan cara kerja AI Agent Seashift
  sebagai rute pelayaran dengan empat persinggahan, dari pemicu hingga persetujuan Owner.
-->
<script lang="ts">
  type IslandStep = {
    islandName: string;
    title: string;
    description: string;
    tools: string[];
  };

  const islands: IslandStep[] = [
    {
      islandName: "Pemicu Masuk",
      title: "Baca cuaca & maklumat",
      description:
        "Peringatan gelombang BMKG dicek otomatis tiap jam, atau surat penutupan KSOP dibaca dan dikonfirmasi operator.",
      tools: ["read_notice"],
    },
    {
      islandName: "Cari Opsi",
      title: "Petakan trip & armada",
      description:
        "Agen mencari trip terdampak 72 jam ke depan, jendela cuaca reda, kapal kosong, dan rute alternatif milik operator.",
      tools: ["find_affected_trips", "check_spare_vessels"],
    },
    {
      islandName: "Hitung Kas",
      title: "Simulasi dihitung kode",
      description:
        "Refund, voucher, dan tiga skenario respons peserta dihitung murni oleh kode biasa agar angka tidak dikarang AI.",
      tools: ["simulate_cash"],
    },
    {
      islandName: "Keputusan",
      title: "Persetujuan di Owner",
      description:
        "Usulan dan alasan tiap langkah diajukan ke Owner dengan nominal terkunci. Jika macet, kasus dialihkan ke manusia.",
      tools: ["submit_for_approval"],
    },
  ];
</script>

<section id="cara-kerja" aria-labelledby="agent-flow-heading" class="alur">
  <!-- Ilustrasi pulau dari udara; multiply membuat matahari tembus di air dangkal -->
  <div class="seni" aria-hidden="true">
    <div class="surya"></div>
    <img src="/images/landing-pulau.webp" alt="" fetchpriority="low" decoding="async" />
  </div>

  <div class="isi">
    <h2 id="agent-flow-heading">
      <span class="tegas">AI mengusulkan.</span>
      <span class="miring">Manusia memutuskan.</span>
    </h2>

    <ol class="rute">
      {#each islands as island, index (island.islandName)}
        <li style={`--urut: ${index}`}>
          <p class="singgah">{island.islandName}</p>
          <div>
            <h3>{island.title}</h3>
            <p class="uraian">{island.description}</p>
            <!-- Nama alat (fungsi kode) yang dipanggil agen di tahap ini -->
            <p class="alat">
              {#each island.tools as tool (tool)}<code>{tool}</code>{/each}
            </p>
          </div>
        </li>
      {/each}
    </ol>
  </div>
</section>

<style>
  .alur {
    --tepi: clamp(20px, 3vw, 48px);
    position: relative; min-height: 100dvh; overflow: clip; background: #FAF7F0; color: #102A3A;
  }
  .seni { position: relative; height: 92vw; pointer-events: none; overflow: clip; }
  .seni img { position: absolute; top: 0; left: 0; width: 100%; max-width: none; mix-blend-mode: multiply; mask-image: linear-gradient(to bottom, #000 52%, transparent 74%); }
  .surya { position: absolute; top: 14vw; right: -10vw; width: 62vw; aspect-ratio: 1; border-radius: 50%; background: #F6DCB0; }
  .isi { position: relative; padding: 8px var(--tepi) 56px; }
  h2 { font-family: var(--font-display); font-size: clamp(2.3rem, 5.4vw, 5rem); line-height: 1.04; letter-spacing: -0.025em; }
  h2 span { display: block; }
  .tegas { font-weight: 700; }
  .miring { font-weight: 500; font-style: italic; color: #16515D; }

  /* Rute putus-putus dengan pelabuhan di tiap tahap; pelabuhan terakhir adalah Owner */
  .rute { margin-top: 32px; }
  .rute li { position: relative; padding: 0 0 28px 34px; }
  .rute li::before { content: ""; position: absolute; left: 7px; top: 14px; bottom: -8px; border-left: 2px dashed #7DA4B0; }
  .rute li:last-child { padding-bottom: 0; }
  .rute li:last-child::before { display: none; }
  .rute li::after { content: ""; position: absolute; left: 0; top: 6px; width: 16px; height: 16px; border: 2px solid #176B73; border-radius: 50%; background: #FAF7F0; }
  .rute li:last-child::after { background: #176B73; }
  .singgah { font-family: var(--font-display); font-size: 1.3rem; font-style: italic; font-weight: 500; line-height: 1.35; color: #16515D; }
  h3 { margin-top: 4px; font-size: 1.05rem; font-weight: 700; line-height: 1.4; }
  .uraian { margin-top: 4px; max-width: 56ch; font-size: 15px; line-height: 1.55; color: #34505E; text-wrap: pretty; }
  .alat { display: flex; flex-wrap: wrap; gap: 2px 16px; margin-top: 6px; }
  .alat code { font-size: 12.5px; color: #176B73; }

  @media (min-width: 900px) {
    .alur { display: grid; align-items: center; }
    /* Di layar sempit, pulau digeser ke kiri agar tidak menabrak judul */
    .seni { --geser: min(0px, 38vw - 80dvh); position: absolute; inset: 0; height: auto; }
    .seni img { left: var(--geser); width: auto; height: 100%; min-height: 100dvh; mask-image: linear-gradient(105deg, #000 48%, transparent 88%); }
    .surya { top: 16dvh; left: calc(46dvh + var(--geser)); right: auto; width: 56dvh; }
    .isi { width: min(56vw, 860px); margin-left: auto; padding: clamp(28px, 6dvh, 72px) var(--tepi) clamp(28px, 6dvh, 72px) 0; }
    h2 { font-size: min(4.6vw, 8.4dvh, 4.6rem); }
    .rute { margin-top: clamp(20px, 4.4dvh, 44px); }
    .rute li { display: grid; grid-template-columns: 9.5rem 1fr; gap: 20px; padding-bottom: clamp(14px, 2.8dvh, 30px); }
    h3 { margin-top: 0; line-height: 1.6; }
    .uraian { margin-top: 0; }
  }

  /* Gerak mengikuti gulir: pulau dan matahari naik beda kecepatan, lalu rute tergambar per pelabuhan */
  .seni img { translate: 0 calc((1 - var(--masuk, 1)) * 14vh); will-change: translate; }
  .surya { translate: 0 calc((1 - var(--masuk, 1)) * 46vh); will-change: translate; }
  .rute li::before { clip-path: inset(0 0 calc((1 - clamp(0, var(--masuk, 1) * 5 - 2 - var(--urut), 1)) * 100%)); }
</style>
