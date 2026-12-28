<script lang="ts">
  import Card from "../ui/Card.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import type { MetricItem } from "../dashboard/dashboardData";
  import type { OverviewData } from "../../lib/types/dashboard";
  import type { UserRole } from "../../lib/api/auth";

  let { data, role, onSelect }: {
    data: OverviewData;
    role: UserRole;
    onSelect: (id: string) => void;
  } = $props();

  // Sama dengan --accent di Card; tombol panah berada di luar kartu, jadi warnanya perlu disalin.
  const ACCENT: Record<MetricItem["tone"], string> = {
    neutral: "var(--ss-ocean)",
    danger: "var(--ss-danger)",
    info: "var(--ss-info)",
    warning: "#bc770f",
  };

  const affected = $derived(data.trips.filter(item => item.affected));
  const owner = $derived(role === "owner");
  const waiting = $derived(data.cases.filter(item => owner
    ? item.status === "submitted" || item.status === "needs_manual_handling"
    : item.status === "draft"));
  const metrics = $derived<Omit<MetricItem, "caption">[]>([
    { id: "trip-mendatang", label: "Trip mendatang", icon: "ship", tone: "neutral", value: data.trips.length },
    { id: "trip-terdampak", label: "Trip terdampak", icon: "alert", tone: "danger", value: affected.length },
    { id: "peserta-terdampak", label: "Peserta terdampak", icon: "users", tone: "info",
      value: affected.reduce((sum, trip) => sum + trip.passengers, 0) },
    { id: "perlu-keputusan", label: owner ? "Perlu keputusan" : "Perlu diajukan",
      icon: "approval", tone: "warning", value: waiting.length },
  ]);
</script>

<section aria-label="Ringkasan operasional">
  {#each metrics as metric (metric.id)}
    <div class="notched" style="--accent: {ACCENT[metric.tone]}">
      <Card variant="metric" tone={metric.tone} class="flex items-center gap-3.5 px-4 py-4" onclick={() => onSelect(metric.id)}>
        <span class="tile"><Icon name={metric.icon} size={24} /></span>
        <span class="text">{metric.label}<strong>{metric.value}</strong></span>
      </Card>
      <!-- Hiasan saja: klik di atasnya tetap diterima tombol kartu di bawahnya. -->
      <span class="arrow" aria-hidden="true"><Icon name="arrow-up-right" size={16} /></span>
    </div>
  {/each}
</section>

<style>
  section { display: grid; grid-template-columns: repeat(4, minmax(0,1fr)); gap: 16px; }

  /*
   * Lekukan di sudut kanan bawah, dengan tombol panah duduk di dalamnya.
   * --b    : sisi kotak lekukan
   * --disc : diameter tombol panah
   * --r    : jari-jari lengkung dalam, sepusat dengan tombol (celah = --b - --disc)
   * --f    : lengkung kecil di tempat potongan bertemu tepi kartu
   * Kartu dipotong dengan mask, jadi border dan isinya ikut hilang di lekukan.
   */
  .notched {
    --b: 52px;
    --disc: 40px;
    --f: 14px;
    --r: calc(var(--b) - var(--disc) / 2);
    position: relative;
    display: grid;
    min-width: 0;
    border-radius: 20px;
    /* Bayangan kartu terpotong mask, jadi pembungkus yang memberi bayangan mengikuti bentuk lekukan. */
    filter: drop-shadow(0 8px 12px color-mix(in srgb, var(--accent) 16%, transparent));
    transition: transform var(--ss-motion);
  }

  .notched :global(.ss-card) {
    box-shadow: inset 0 2px #ffffffc9;
    transform: none;
    /* Border tidak ikut melengkung di lekukan, jadi warnanya dibuat tetap tipis, juga saat hover. */
    border-color: color-mix(in srgb, var(--accent) 15%, white);
    --solid: linear-gradient(#000 0 0);
    --round: radial-gradient(circle at 0 0, #000 calc(var(--f) - 0.5px), transparent var(--f));
    mask:
      var(--solid) 0 0 / calc(100% - var(--b) - var(--f)) 100% no-repeat,
      var(--solid) right var(--b) top 0 / var(--f) calc(100% - var(--f)) no-repeat,
      var(--round) right var(--b) bottom 0 / var(--f) var(--f) no-repeat,
      var(--solid) 0 0 / 100% calc(100% - var(--b) - var(--f)) no-repeat,
      var(--solid) left 0 bottom var(--b) / calc(100% - var(--f)) var(--f) no-repeat,
      var(--round) right 0 bottom var(--b) / var(--f) var(--f) no-repeat,
      radial-gradient(circle at 100% 100%, transparent calc(var(--r) - 0.5px), #000 var(--r))
        right calc(var(--b) - var(--r)) bottom calc(var(--b) - var(--r)) / var(--r) var(--r) no-repeat;
  }

  /* Cincin fokus di pembungkus, karena mask juga memotong outline tombol. */
  .notched :global(.ss-card:focus-visible) { outline: none; }
  .notched:has(:global(:focus-visible)) { outline: 2px solid var(--accent); outline-offset: 3px; }

  .tile { display: grid; place-items: center; flex: none; }
  .tile {
    width: 48px; height: 48px; border-radius: 16px; color: white;
    background: linear-gradient(145deg,color-mix(in srgb,var(--accent),white 34%),var(--accent) 75%,color-mix(in srgb,var(--accent),black 14%));
    box-shadow: inset 0 2px 2px #ffffff52, 0 6px 12px -4px color-mix(in srgb,var(--accent) 54%,transparent);
  }

  .arrow {
    position: absolute; right: 0; bottom: 0;
    display: grid; place-items: center;
    width: var(--disc); height: var(--disc); border-radius: 50%;
    color: var(--accent); background: white;
    border: 1px solid color-mix(in srgb, var(--accent) 18%, white);
    pointer-events: none;
    transition: background-color var(--ss-motion), color var(--ss-motion), scale var(--ss-motion);
  }
  .arrow :global(svg) { transition: translate var(--ss-motion); }

  @media (hover: hover) {
    .notched:hover .arrow { background: var(--accent); color: white; border-color: var(--accent); }
  }
  @media (hover: hover) and (prefers-reduced-motion: no-preference) {
    .notched:hover { transform: translateY(-3px); }
    .notched:hover .arrow { scale: 1.06; }
    .notched:hover .arrow :global(svg) { translate: 1px -1px; }
  }

  .text { font-size: 12.5px; font-weight: 600; color: #405964; line-height: 1.35; }
  strong { display: block; margin-top: 7px; font-size: 32px; line-height: 1.05; letter-spacing: -1px; color: var(--ss-coastal); }
  @container (max-width: 1080px) {
    section :global(.ss-card) { padding: 14px; gap: 10px; }
    .tile { width: 41px; height: 41px; border-radius: 13px; }
    .text { font-size: 12px; }
  }
  @container (max-width: 935px) {
    section { grid-template-columns: repeat(2, minmax(0,1fr)); gap: 12px; }
  }
  @container (max-width: 490px) {
    .notched { --b: 42px; --disc: 32px; --f: 12px; }
    .arrow :global(svg) { width: 14px; height: 14px; }
    section :global(.ss-card) { flex-direction: column; align-items: start; gap: 5px; padding: 11px 12px; }
    .tile { width: 30px; height: 30px; border-radius: 10px; }
    .tile :global(svg) { width: 17px; }
    .text { font-size: 11.5px; }
    strong { font-size: 25px; margin-top: 3px; }
  }
</style>
