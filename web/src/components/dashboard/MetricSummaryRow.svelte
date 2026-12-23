<!--
  MetricSummaryRow.svelte
  Empat kartu metrik operasional datar berwarna putih tanpa gradasi atau hiasan gelombang.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import type { MetricItem } from "./dashboardData";

  let {
    metrics,
    onSelectMetric,
  }: {
    metrics: MetricItem[];
    onSelectMetric?: (id: string) => void;
  } = $props();

  function iconToneClass(tone: MetricItem["tone"]): string {
    switch (tone) {
      case "danger":
        return "text-[#DC2626]";
      case "info":
        return "text-[#0284C7]";
      case "warning":
        return "text-[#D97706]";
      default:
        return "text-[#176B73]";
    }
  }
</script>

<section
  aria-label="Ringkasan operasional"
  class="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4"
>
  {#each metrics as metric (metric.id)}
    <button
      type="button"
      onclick={() => onSelectMetric?.(metric.id)}
      class="group flex flex-col justify-between rounded-xl border border-[#E5E7EB] bg-white p-5 text-left transition-colors hover:border-[#CBD5E1] hover:bg-[#FAFAFA]"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="flex items-center gap-2 text-xs font-medium text-[#475569]">
          <DashboardIcon
            name={metric.icon}
            size={16}
            class={iconToneClass(metric.tone)}
          />
          {metric.label}
        </span>

        <DashboardIcon
          name="arrow-up-right"
          size={15}
          class="text-[#94A3B8] transition-colors group-hover:text-[#0F172A]"
        />
      </div>

      <div class="mt-4 flex items-baseline justify-between gap-2">
        <span
          class="text-3xl font-bold tracking-tight text-[#0F172A] tabular-nums"
        >
          {metric.value}
        </span>
        <span class="text-xs text-[#64748B]">{metric.caption}</span>
      </div>
    </button>
  {/each}
</section>
