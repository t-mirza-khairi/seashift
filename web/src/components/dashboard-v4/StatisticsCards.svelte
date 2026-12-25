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
    <Card variant="metric" tone={metric.tone} class="flex items-center gap-3.5 px-4 py-4" onclick={() => onSelect(metric.id)}>
      <span class="tile"><Icon name={metric.icon} size={24} /></span>
      <span class="text">{metric.label}<strong>{metric.value}</strong></span>
      <span class="arrow"><Icon name="arrow-up-right" size={15} /></span>
    </Card>
  {/each}
</section>

<style>
  section { display: grid; grid-template-columns: repeat(4, minmax(0,1fr)); gap: 16px; }
  .tile, .arrow { display: grid; place-items: center; flex: none; }
  .tile {
    width: 48px; height: 48px; border-radius: 16px; color: white;
    background: linear-gradient(145deg,color-mix(in srgb,var(--accent),white 34%),var(--accent) 75%,color-mix(in srgb,var(--accent),black 14%));
    box-shadow: inset 0 2px 2px #ffffff52, 0 6px 12px -4px color-mix(in srgb,var(--accent) 54%,transparent);
  }
  .arrow {
    position: absolute; top: 12px; right: 12px; color: var(--accent);
    height: 24px; width: 24px; background: #ffffffdf; border-radius: 50%; box-shadow: 0 1px 4px #123b4a12;
  }
  .text { font-size: 12.5px; font-weight: 600; color: #405964; line-height: 1.35; }
  strong { display: block; margin-top: 7px; font-size: 32px; line-height: 1.05; letter-spacing: -1px; color: var(--ss-coastal); }
  @container (max-width: 1080px) {
    section :global(.ss-card) { padding: 14px; gap: 10px; }
    .tile { width: 41px; height: 41px; border-radius: 13px; }
    .arrow { top: 7px; right: 8px; width: 20px; height: 20px; }
    .text { font-size: 12px; }
  }
  @container (max-width: 935px) {
    section { grid-template-columns: repeat(2, minmax(0,1fr)); gap: 12px; }
  }
  @container (max-width: 490px) {
    section :global(.ss-card) { flex-direction: column; align-items: start; gap: 5px; padding: 11px 12px; }
    .tile { width: 30px; height: 30px; border-radius: 10px; }
    .tile :global(svg) { width: 17px; }
    .text { font-size: 11.5px; }
    strong { font-size: 25px; margin-top: 3px; }
  }
</style>
