<!--
  WeatherMonitorCard.svelte
  Ringkasan kondisi Perairan BMKG dengan desain putih bersih tanpa ilustrasi atau gradasi dekoratif.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import type { WeatherSnapshot } from "./dashboardData";

  let {
    weather,
    onOpenDetail,
  }: {
    weather: WeatherSnapshot;
    onOpenDetail?: () => void;
  } = $props();

  const statusClasses = $derived(
    weather.statusTone === "danger"
      ? "border-[#FECACA] bg-[#FEF2F2] text-[#B91C1C]"
      : weather.statusTone === "warning"
        ? "border-[#FDE68A] bg-[#FFFBEB] text-[#92400E]"
        : "border-[#A7F3D0] bg-[#ECFDF5] text-[#047857]"
  );

  const dotClasses = $derived(
    weather.statusTone === "danger"
      ? "bg-[#DC2626]"
      : weather.statusTone === "warning"
        ? "bg-[#D97706]"
        : "bg-[#059669]"
  );
</script>

<section
  aria-label="Pemantauan cuaca Perairan"
  class="rounded-xl border border-[#E5E7EB] bg-white p-5 sm:p-6"
>
  <div
    class="flex flex-col gap-4 border-b border-[#F1F5F9] pb-4 sm:flex-row sm:items-center sm:justify-between"
  >
    <div class="min-w-0">
      <div class="flex flex-wrap items-center gap-2.5">
        <h2 class="text-lg font-semibold tracking-tight text-[#0F172A]">
          {weather.seaArea}
        </h2>
        <span
          class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium {statusClasses}"
        >
          <span class="h-1.5 w-1.5 rounded-full {dotClasses}"></span>
          {weather.statusLabel}
        </span>
      </div>
      <p class="mt-1 flex items-center gap-1.5 text-xs text-[#64748B]">
        <DashboardIcon name="clock" size={14} class="text-[#94A3B8]" />
        <span>{weather.updatedAt}</span>
        <span aria-hidden="true">·</span>
        <span>{weather.source}</span>
      </p>
    </div>

    <button
      type="button"
      onclick={() => onOpenDetail?.()}
      class="inline-flex w-fit items-center gap-1.5 rounded-lg border border-[#E5E7EB] bg-white px-3.5 py-2 text-xs font-semibold text-[#0F172A] transition-colors hover:border-[#CBD5E1] hover:bg-[#F8FAFC]"
    >
      <span>Detail cuaca</span>
      <DashboardIcon name="chevron-right" size={14} class="text-[#64748B]" />
    </button>
  </div>

  <dl class="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-3 sm:divide-x sm:divide-[#F1F5F9]">
    <div class="flex items-start gap-3">
      <div
        class="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[#E5E7EB] bg-white text-[#475569]"
      >
        <DashboardIcon name="waves" size={16} />
      </div>
      <div>
        <dt class="text-xs font-medium text-[#64748B]">Tinggi gelombang</dt>
        <dd class="mt-0.5 text-lg font-semibold text-[#0F172A] tabular-nums">
          {weather.waveHeight}
        </dd>
      </div>
    </div>

    <div class="flex items-start gap-3 sm:pl-4">
      <div
        class="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[#E5E7EB] bg-white text-[#475569]"
      >
        <DashboardIcon name="wind" size={16} />
      </div>
      <div>
        <dt class="text-xs font-medium text-[#64748B]">Kecepatan angin</dt>
        <dd class="mt-0.5 text-lg font-semibold text-[#0F172A] tabular-nums">
          {weather.windSpeed}
        </dd>
      </div>
    </div>

    <div class="flex items-start gap-3 sm:pl-4">
      <div
        class="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[#E5E7EB] bg-white text-[#475569]"
      >
        <DashboardIcon name="weather" size={16} />
      </div>
      <div>
        <dt class="text-xs font-medium text-[#64748B]">Status pemantauan</dt>
        <dd class="mt-0.5 text-sm font-medium text-[#0F172A]">
          Pembaruan otomatis aktif
        </dd>
      </div>
    </div>
  </dl>
</section>
