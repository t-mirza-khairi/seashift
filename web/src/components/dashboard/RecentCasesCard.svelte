<!--
  RecentCasesCard.svelte
  Daftar Kasus terbaru berbasis baris datar dengan garis pemisah halus.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import type { CaseItem } from "./dashboardData";

  let {
    cases,
    onSelectCase,
    onViewAll,
  }: {
    cases: CaseItem[];
    onSelectCase?: (item: CaseItem) => void;
    onViewAll?: () => void;
  } = $props();

  function badgeClasses(tone: CaseItem["statusTone"]): string {
    switch (tone) {
      case "warning":
        return "border-[#FDE68A] bg-[#FFFBEB] text-[#92400E]";
      case "info":
        return "border-[#BAE6FD] bg-[#F0F9FF] text-[#0369A1]";
      default:
        return "border-[#A7F3D0] bg-[#ECFDF5] text-[#047857]";
    }
  }

  function dotClasses(tone: CaseItem["statusTone"]): string {
    switch (tone) {
      case "warning":
        return "bg-[#D97706]";
      case "info":
        return "bg-[#0284C7]";
      default:
        return "bg-[#059669]";
    }
  }
</script>

<section
  aria-label="Kasus terbaru"
  class="flex flex-col rounded-xl border border-[#E5E7EB] bg-white"
>
  <div
    class="flex items-center justify-between border-b border-[#E5E7EB] px-5 py-4"
  >
    <h2 class="text-sm font-semibold text-[#0F172A]">Kasus terbaru</h2>
    <button
      type="button"
      onclick={() => onViewAll?.()}
      class="inline-flex items-center gap-1 text-xs font-medium text-[#176B73] transition-colors hover:text-[#12565D]"
    >
      <span>Lihat semua</span>
      <DashboardIcon name="chevron-right" size={14} />
    </button>
  </div>

  {#if cases.length === 0}
    <div class="px-5 py-10 text-center">
      <p class="text-sm font-medium text-[#0F172A]">Tidak ada Kasus cocok</p>
      <p class="mt-1 text-xs text-[#64748B]">
        Coba ubah kata kunci pencarian untuk melihat Kasus lain.
      </p>
    </div>
  {:else}
    <ul class="divide-y divide-[#F1F5F9]">
      {#each cases as item (item.id)}
        <li>
          <button
            type="button"
            onclick={() => onSelectCase?.(item)}
            class="flex w-full flex-col gap-3 px-5 py-4 text-left transition-colors hover:bg-[#FAFAFA] sm:flex-row sm:items-center sm:justify-between"
          >
            <div class="flex min-w-0 items-center gap-3.5">
              <div
                class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-[#E5E7EB] bg-white text-[#475569]"
              >
                <DashboardIcon name={item.icon} size={17} />
              </div>

              <div class="min-w-0">
                <p class="truncate text-sm font-medium text-[#0F172A]">
                  {item.title}
                </p>
                <p class="mt-0.5 text-xs text-[#64748B] tabular-nums">
                  {item.id} · {item.tripCount} Trip · {item.dateLabel}
                </p>
              </div>
            </div>

            <div class="flex items-center justify-between gap-3 sm:justify-end">
              <span
                class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium whitespace-nowrap {badgeClasses(
                  item.statusTone
                )}"
              >
                <span
                  class="h-1.5 w-1.5 rounded-full {dotClasses(item.statusTone)}"
                ></span>
                {item.statusLabel}
              </span>

              <DashboardIcon
                name="chevron-right"
                size={15}
                class="text-[#94A3B8]"
              />
            </div>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</section>
