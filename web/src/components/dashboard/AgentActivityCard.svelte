<!--
  AgentActivityCard.svelte
  Log kronologis Aktivitas AI untuk Kasus yang sedang diproses agen.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import type { ActivityItem } from "./dashboardData";

  let {
    activities,
    onViewHistory,
  }: {
    activities: ActivityItem[];
    onViewHistory?: () => void;
  } = $props();
</script>

<section
  aria-label="Aktivitas AI"
  class="flex flex-col rounded-xl border border-[#E5E7EB] bg-white"
>
  <div
    class="flex items-center justify-between border-b border-[#E5E7EB] px-5 py-4"
  >
    <div class="flex items-center gap-2">
      <DashboardIcon name="agent" size={16} class="text-[#176B73]" />
      <h2 class="text-sm font-semibold text-[#0F172A]">Aktivitas AI</h2>
    </div>

    <button
      type="button"
      onclick={() => onViewHistory?.()}
      class="inline-flex items-center gap-1.5 text-xs font-medium text-[#64748B] transition-colors hover:text-[#0F172A]"
    >
      <DashboardIcon name="clock" size={14} />
      <span>Riwayat</span>
    </button>
  </div>

  <ol class="divide-y divide-[#F1F5F9]">
    {#each activities as activity (activity.id)}
      <li class="flex items-start justify-between gap-4 px-5 py-4">
        <div class="flex min-w-0 items-start gap-3">
          <span
            class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border border-[#A7F3D0] bg-[#ECFDF5] text-[#059669]"
          >
            <DashboardIcon name="check" size={12} />
          </span>

          <div class="min-w-0">
            <p class="text-sm font-medium text-[#0F172A]">{activity.title}</p>
            <p class="mt-0.5 text-xs leading-relaxed text-[#64748B]">
              {activity.detail}
            </p>
          </div>
        </div>

        <time
          class="shrink-0 text-xs font-medium text-[#94A3B8] tabular-nums"
        >
          {activity.time}
        </time>
      </li>
    {/each}
  </ol>
</section>
