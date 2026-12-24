<script lang="ts">
  import Icon from "../icons/DashboardIcon.svelte";
  import Badge from "../ui/Badge.svelte";
  import type { WeatherCardData } from "../../lib/types/dashboard";
  import scene from "./sabang.svg";

  let { weather, state = "ready", error = null, onDetail, onRetry }: {
    weather: WeatherCardData | null;
    state?: "loading" | "ready" | "error";
    error?: string | null;
    onDetail: () => void;
    onRetry?: () => void;
  } = $props();
  // Snapshot kosong (fetched_at null) bukan "data lama": belum ada data sama sekali.
  const old = $derived(weather !== null && weather.stale && weather.fetched_at !== null);
  const wave = "M2 22Q13 20 22 13T41 14T61 10T84 6T104 12T130 8T154 10";
</script>

<section aria-labelledby="area" aria-busy={state === "loading"}>
  <img src={scene} alt="" />
  <div class="label"><Icon name="waves" size={19} />Pemantauan cuaca</div>
  {#if state === "loading" || weather === null}
    <h2 id="area">{state === "error" ? "Data cuaca belum dapat dimuat" : "Memuat data cuaca…"}</h2>
    {#if state === "error"}
      <p role="alert">{error ?? "Data cuaca gagal dimuat."}</p>
      {#if onRetry}<button class="retry" onclick={onRetry}>Coba lagi</button>{/if}
    {:else}
      <p role="status">Mengambil snapshot BMKG terakhir dari server.</p>
    {/if}
  {:else}
  <h2 id="area">{weather.seaArea}</h2>
  <dl>
    <div>
      <dt><Icon name="waves" size={17} />Tinggi gelombang</dt>
      <dd>{weather.waveHeight}</dd>
    </div>
    {#if weather.windSpeed !== null}
      <div>
        <dt><Icon name="wind" size={17} />Kecepatan angin</dt>
        <dd>{weather.windSpeed}</dd>
      </div>
    {/if}
  </dl>
  <p><Icon name="clock" size={14} />{weather.updatedAt} · {weather.source}</p>
  <div class="status">
    <Badge tone={weather.statusTone === "normal" ? "info" : weather.statusTone}>{weather.statusLabel}</Badge>
    {#if old}<Badge tone="danger">Data lama</Badge>{/if}
  </div>
  <button onclick={onDetail}>
    <svg viewBox="0 0 156 32" preserveAspectRatio="none" aria-hidden="true">
      <path d={wave + "V32H2Z"} fill="#48a9a655" />
      <path d={wave} fill="none" stroke="#98efdc" stroke-width="3" />
    </svg>
    Detail cuaca <Icon name="chevron-right" size={14} />
  </button>
  {/if}
</section>

<style>
  section {
    isolation: isolate; position: relative; overflow: hidden;
    padding: 24px 28px; min-height: 220px; border-radius: 22px;
    background: #124958; color: white; box-shadow: var(--ss-shadow-card);
    display: flex; flex-direction: column; justify-content: center;
  }
  img { position: absolute; inset: 0 0 0 auto; width: 76%; height: 100%; z-index: -2; object-fit: cover; object-position: right 60%; }
  section::before {
    content: ""; position: absolute; inset: 0; z-index: -1;
    background: linear-gradient(90deg,#103e4e 1%,#124958 25%,#124958f0 31%,#12495896 46%,transparent 69%);
  }
  .label, dt, p, button { display: flex; align-items: center; gap: 7px; }
  .label { text-transform: uppercase; font-size: 10.5px; font-weight: 700; letter-spacing: 1.65px; color: #b4e6dd; }
  h2 { font-size: clamp(23px,1.94vw,32px); font-weight: 700; letter-spacing: -.035em; line-height: 1.3; margin: 6px 0 14px; }
  dl { display: flex; gap: 22px; margin-bottom: 17px; }
  dl div + div { border-left: 1px solid #ffffff40; padding-left: 22px; }
  dt, p { color: #d8eeee; font-size: 12px; }
  dt :global(svg) { color: #9ee1d7; }
  dd { font-size: 21px; font-weight: 700; letter-spacing: -.6px; }
  .status { position: absolute; top: 20px; right: 22px; display: flex; gap: 6px; flex-wrap: wrap; justify-content: flex-end; }
  .retry { position: static; width: fit-content; margin-top: 12px; }
  button {
    position: absolute; right: 20px; bottom: 18px; border-radius: 11px;
    background: #103c4bd9; font-size: 12px; font-weight: 600; cursor: pointer;
    border: 1px solid #ffffff55; padding: 8px 13px; backdrop-filter: blur(8px);
  }
  button:hover { background: #103c4b; }
  button:focus-visible { outline: 3px solid white; outline-offset: 2px; }
  button > svg { width: 72px; height: 25px; }
  @container (max-width: 840px) {
    img { width: 93%; object-position: 72% center; }
    section::before { background: linear-gradient(90deg,#103e4e 5%,#124958ed 36%,#1249587a 60%,transparent 85%); }
    button > svg { display: none; }
  }
  @container (max-width: 580px) {
    section { justify-content: flex-start; padding: 17px 15px 145px; }
    img { inset: auto 0 0 auto; height: 175px; width: 100%; object-position: 85% 60%; }
    section::before { background: linear-gradient(to top, transparent 88px, #124958 170px); }
    .status { left: 12px; top: auto; right: auto; bottom: 16px; }
    button { bottom: 11px; right: 12px; padding: 9px; }
    button > svg { display: block; width: 44px; height: 19px; }
    h2 { font-size: 21px; }
    dl { gap: 12px; margin-bottom: 10px; }
    dl div + div { padding-left: 12px; }
    dt, p { font-size: 11px; }
    dd { font-size: 19px; }
  }
  @container (max-width: 355px) {
    button > svg { display: none; }
    .status :global(.ss-badge) { font-size: 10px; padding-inline: 6px; }
    dt { gap: 4px; }
  }
</style>
