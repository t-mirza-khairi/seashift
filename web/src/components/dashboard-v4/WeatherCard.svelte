<script lang="ts">
  import Icon from "../icons/DashboardIcon.svelte";
  import Badge from "../ui/Badge.svelte";
  import type { WeatherSlide } from "../../lib/types/dashboard";
  import scene from "./sabang.svg";

  let {
    slides = [],
    state: loadState = "ready",
    error = null,
    onDetail,
    onRetry,
  }: {
    slides: WeatherSlide[];
    state?: "loading" | "ready" | "error";
    error?: string | null;
    onDetail: (slide: WeatherSlide) => void;
    onRetry?: () => void;
  } = $props();

  let activeIndex = $state(0);
  let paused = $state(false);
  let touchStartX = 0;
  let touchStartY = 0;

  // Jaga indeks tetap valid saat daftar Trip berubah.
  $effect(() => {
    if (slides.length === 0) {
      activeIndex = 0;
    } else if (activeIndex >= slides.length) {
      activeIndex = 0;
    }
  });

  // Ganti slide otomatis setiap 6 detik bila ada lebih dari satu Trip/perairan.
  $effect(() => {
    if (slides.length <= 1 || paused) return;
    if (typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      return;
    }
    const timer = window.setInterval(() => {
      activeIndex = (activeIndex + 1) % slides.length;
    }, 6000);
    return () => window.clearInterval(timer);
  });

  const current = $derived<WeatherSlide | null>(slides[activeIndex] ?? null);
  // Snapshot kosong (fetched_at null) bukan "data lama": belum ada data sama sekali.
  const old = $derived(current !== null && current.stale && current.fetched_at !== null);
  const wave = "M2 22Q13 20 22 13T41 14T61 10T84 6T104 12T130 8T154 10";

  function prevSlide() {
    if (slides.length <= 1) return;
    activeIndex = (activeIndex - 1 + slides.length) % slides.length;
  }

  function nextSlide() {
    if (slides.length <= 1) return;
    activeIndex = (activeIndex + 1) % slides.length;
  }

  function handleTouchStart(event: TouchEvent) {
    if (slides.length <= 1 || event.touches.length !== 1) return;
    touchStartX = event.touches[0].clientX;
    touchStartY = event.touches[0].clientY;
    paused = true;
  }

  function handleTouchEnd(event: TouchEvent) {
    paused = false;
    if (slides.length <= 1 || event.changedTouches.length !== 1) return;
    const dx = event.changedTouches[0].clientX - touchStartX;
    const dy = event.changedTouches[0].clientY - touchStartY;
    if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy)) {
      if (dx < 0) nextSlide();
      else prevSlide();
    }
  }
</script>

<section
  aria-labelledby="area"
  aria-busy={loadState === "loading"}
  aria-roledescription={slides.length > 1 ? "carousel" : undefined}
  onmouseenter={() => (paused = true)}
  onmouseleave={() => (paused = false)}
  onfocusin={() => (paused = true)}
  onfocusout={() => (paused = false)}
  ontouchstart={handleTouchStart}
  ontouchend={handleTouchEnd}
>
  <img src={scene} alt="" />
  <div class="top-row">
    <div class="label">
      <Icon name="waves" size={19} />
      Pemantauan cuaca
      {#if slides.length > 1}
        <span class="counter" aria-live="polite">{activeIndex + 1} / {slides.length}</span>
      {/if}
    </div>
  </div>

  {#if loadState === "loading" || current === null}
    <h2 id="area">{loadState === "error" ? "Data cuaca belum dapat dimuat" : "Memuat data cuaca…"}</h2>
    {#if loadState === "error"}
      <p role="alert">{error ?? "Data cuaca gagal dimuat."}</p>
      {#if onRetry}<button type="button" class="detail-btn retry" onclick={onRetry}>Coba lagi</button>{/if}
    {:else}
      <p role="status">Mengambil snapshot BMKG terakhir dari server.</p>
    {/if}
  {:else}
    {#if current.tripName}
      <p class="trip-meta">
        <Icon name="ship" size={14} />
        <strong>{current.tripName}</strong>
        {#if current.departureLabel}
          <span>· {current.departureLabel}</span>
        {/if}
        {#if current.vesselName}
          <span>· {current.vesselName}</span>
        {/if}
      </p>
    {/if}

    <h2 id="area">{current.seaArea}</h2>

    <div class="status">
      <Badge tone={current.statusTone === "normal" ? "info" : current.statusTone} glyph={current.statusTone === "normal" ? undefined : "wave"}>{current.statusLabel}</Badge>
      {#if current.affectedByWave}
        <Badge tone="danger">Melewati batas kapal</Badge>
      {/if}
      {#if old}<Badge tone="danger">Data lama</Badge>{/if}
    </div>

    <dl>
      <div>
        <dt><Icon name="waves" size={17} />Tinggi gelombang</dt>
        <dd>{current.waveHeight}</dd>
      </div>
      {#if current.vesselMaxWaveM !== undefined}
        <div>
          <dt><Icon name="ship" size={16} />Batas kapal</dt>
          <dd>{current.vesselMaxWaveM.toLocaleString("id-ID", { maximumFractionDigits: 2 })} m</dd>
        </div>
      {/if}
      {#if current.windSpeed !== null}
        <div>
          <dt><Icon name="wind" size={17} />Kecepatan angin</dt>
          <dd>{current.windSpeed}</dd>
        </div>
      {/if}
    </dl>

    <div class="bottom-row">
      <p class="updated"><Icon name="clock" size={14} />{current.updatedAt} · {current.source}</p>
      {#if slides.length > 1}
        <div class="carousel-controls" role="group" aria-label="Navigasi slide cuaca Trip">
          <button type="button" class="nav-btn" aria-label="Slide sebelumnya" onclick={prevSlide}>
            <Icon name="chevron-right" size={14} class="rotate-180" />
          </button>
          <div class="dots">
            {#each slides as slide, idx (slide.id)}
              <button
                type="button"
                class={["dot", { active: idx === activeIndex }]}
                aria-label={`Slide ${idx + 1}: ${slide.tripName ?? slide.seaArea}`}
                aria-current={idx === activeIndex ? "true" : undefined}
                onclick={() => (activeIndex = idx)}
              ></button>
            {/each}
          </div>
          <button type="button" class="nav-btn" aria-label="Slide berikutnya" onclick={nextSlide}>
            <Icon name="chevron-right" size={14} />
          </button>
        </div>
      {/if}
    </div>

    <button type="button" class="detail-btn" onclick={() => onDetail(current)}>
      <svg viewBox="0 0 156 32" preserveAspectRatio="none" aria-hidden="true">
        <path d={wave + "V32H2Z"} fill="#48a9a655" />
        <path d={wave} fill="none" stroke="#98efdc" stroke-width="3" />
      </svg>
      <span>Detail cuaca</span>
      <Icon name="chevron-right" size={15} />
    </button>
  {/if}
</section>

<style>
  section {
    isolation: isolate; position: relative; overflow: hidden;
    padding: 24px 28px; min-height: 230px; border-radius: 22px;
    background: #124958; color: white; box-shadow: var(--ss-shadow-card);
    display: flex; flex-direction: column; justify-content: center;
  }
  img { position: absolute; inset: 0 0 0 auto; width: 76%; height: 100%; z-index: -2; object-fit: cover; object-position: right 60%; }
  section::before {
    content: ""; position: absolute; inset: 0; z-index: -1;
    background: linear-gradient(90deg,#103e4e 1%,#124958 25%,#124958f0 31%,#12495896 46%,transparent 69%);
  }
  .label, dt, p, .detail-btn { display: flex; align-items: center; gap: 7px; }
  .label { text-transform: uppercase; font-size: 10.5px; font-weight: 700; letter-spacing: 1.65px; color: #b4e6dd; }
  .counter {
    margin-left: 6px; padding: 2px 8px; border-radius: 999px;
    background: #ffffff22; color: #e9f9f6; font-size: 10px; letter-spacing: .4px;
    font-variant-numeric: tabular-nums;
  }
  .trip-meta {
    margin-top: 8px; flex-wrap: wrap; gap: 5px; font-size: 12.5px; color: #c7ece5;
  }
  .trip-meta strong { color: white; font-weight: 600; }
  h2 {
    font-size: clamp(22px,1.94vw,31px); font-weight: 700; letter-spacing: -.035em;
    line-height: 1.25; margin: 6px 0 14px; max-width: 66%; text-wrap: balance;
  }
  dl { display: flex; flex-wrap: wrap; gap: 22px; margin-bottom: 16px; }
  dl div + div { border-left: 1px solid #ffffff40; padding-left: 22px; }
  dt, p { color: #d8eeee; font-size: 12px; }
  dt :global(svg) { color: #9ee1d7; flex-shrink: 0; }
  dd { font-size: 21px; font-weight: 700; letter-spacing: -.6px; font-variant-numeric: tabular-nums; }
  .bottom-row { display: flex; flex-wrap: wrap; align-items: center; gap: 14px; max-width: 68%; }
  .carousel-controls { display: inline-flex; align-items: center; gap: 6px; }
  .nav-btn {
    display: grid; place-items: center; width: 28px; height: 28px; border-radius: 999px;
    border: 1px solid #ffffff45; background: #103c4bb8; color: white; cursor: pointer;
    transition: background var(--ss-motion), border-color var(--ss-motion);
  }
  .nav-btn:hover { background: #103c4b; border-color: #ffffff80; }
  .nav-btn:focus-visible { outline: 2px solid white; outline-offset: 2px; }
  .dots { display: inline-flex; align-items: center; gap: 5px; }
  .dot {
    width: 7px; height: 7px; border-radius: 999px; border: 0; padding: 0;
    background: #ffffff52; cursor: pointer; transition: width .2s ease, background .2s ease;
  }
  .dot.active { width: 18px; background: #98efdc; }
  .dot:focus-visible { outline: 2px solid white; outline-offset: 2px; }
  .status { position: absolute; top: 20px; right: 22px; display: flex; gap: 6px; flex-wrap: wrap; justify-content: flex-end; max-width: 45%; }
  .retry { position: static; width: fit-content; margin-top: 12px; }
  .detail-btn {
    position: absolute; right: 20px; bottom: 18px; border-radius: 11px;
    background: #103c4bd9; font-size: 12px; font-weight: 600; cursor: pointer;
    border: 1px solid #ffffff55; padding: 8px 13px; backdrop-filter: blur(8px);
    transition: background var(--ss-motion), border-color var(--ss-motion), transform .15s ease;
  }
  .detail-btn:hover { background: #103c4b; }
  .detail-btn:focus-visible { outline: 3px solid white; outline-offset: 2px; }
  .detail-btn > svg { width: 72px; height: 25px; }
  @container (max-width: 840px) {
    img { width: 93%; object-position: 72% center; }
    section::before { background: linear-gradient(90deg,#103e4e 5%,#124958ed 36%,#1249587a 60%,transparent 85%); }
    .detail-btn > svg { display: none; }
    h2, .bottom-row { max-width: 100%; }
  }
  @container (max-width: 580px) {
    section {
      justify-content: flex-start;
      padding: 18px 16px 16px;
      min-height: 0;
      border-radius: 20px;
    }
    img {
      inset: 0;
      width: 100%;
      height: 100%;
      object-position: 61% 62%;
      opacity: 1;
    }
    section::before {
      background: linear-gradient(
        170deg,
        #103e4ef2 0%,
        #124958e0 44%,
        #1249589e 74%,
        #0f3b4ad1 100%
      );
    }
    .top-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .label {
      width: 100%;
      font-size: 10.5px;
      letter-spacing: 1.35px;
    }
    .counter {
      margin-left: auto;
      padding: 3px 9px;
      font-size: 10.5px;
    }
    .trip-meta {
      margin-top: 10px;
      font-size: 12px;
      line-height: 1.4;
      color: #cbece6;
    }
    h2 {
      font-size: 21px;
      line-height: 1.22;
      letter-spacing: -0.025em;
      margin: 6px 0 10px;
      max-width: 100%;
    }
    .status {
      position: static;
      max-width: 100%;
      justify-content: flex-start;
      gap: 6px;
      margin-bottom: 14px;
    }
    dl {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 12px 16px;
      margin: 0 0 14px;
      padding: 12px 0;
      border-top: 1px solid rgb(255 255 255 / 0.14);
      border-bottom: 1px solid rgb(255 255 255 / 0.14);
    }
    dl div + div {
      border-left: 0;
      padding-left: 0;
    }
    dt {
      font-size: 11.5px;
      color: #b7e3dc;
      gap: 5px;
    }
    dd {
      margin-top: 3px;
      font-size: 21px;
      line-height: 1.2;
      letter-spacing: -0.02em;
    }
    .bottom-row {
      max-width: 100%;
      justify-content: space-between;
      gap: 10px;
      margin-bottom: 12px;
    }
    .updated {
      font-size: 11.5px;
      color: #bce4de;
    }
    .nav-btn {
      width: 34px;
      height: 34px;
      border-color: rgb(255 255 255 / 0.28);
      background: rgb(16 60 75 / 0.72);
    }
    .nav-btn:active {
      transform: scale(0.95);
      background: #103c4b;
    }
    .detail-btn {
      position: static;
      align-self: flex-end;
      width: fit-content;
      min-height: 42px;
      padding: 8px 13px;
      border-radius: 11px;
      font-size: 12px;
      font-weight: 600;
      background: #103c4bd9;
      border: 1px solid #ffffff55;
      backdrop-filter: blur(8px);
    }
    .detail-btn:active {
      transform: scale(0.98);
      background: #103c4b;
    }
    .detail-btn > svg {
      display: block;
      width: 56px;
      height: 22px;
    }
    .retry {
      align-self: flex-start;
      width: fit-content;
      justify-content: center;
    }
  }
  @container (max-width: 355px) {
    section {
      padding: 16px 14px 14px;
    }
    h2 {
      font-size: 19px;
    }
    dd {
      font-size: 19px;
    }
    dt {
      gap: 4px;
      font-size: 11px;
    }
  }
</style>
