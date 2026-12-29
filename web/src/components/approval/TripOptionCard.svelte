<!--
  TripOptionCard.svelte
  Menampilkan identitas satu Trip Terdampak, perbandingan semua Opsi Trip dalam satu tampilan
  sejajar (skenario campuran perkiraan + selisih beban kas), dan rincian 3 skenario yang dapat dibuka.
  Nominal dihitung otomatis dari Kebijakan Pembatalan tanpa input ubah manual.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import Card from "../ui/Card.svelte";
  import Badge from "../ui/Badge.svelte";
  import {
    formatDateTimeId,
    formatRupiah,
    optionKindLabel,
    type CaseTripDetail,
    type CashScenario,
    type TripOptionKind,
  } from "../../lib/api/cases";
  import {
    compareTripOptions,
    formatAffectedReasons,
    optionTitle,
    tripHeading,
    type OptionCashComparison,
  } from "../../lib/approval";

  let {
    trip,
    index,
    selectedOptionId = null,
    canSelect = false,
    onSelectOption,
  }: {
    trip: CaseTripDetail;
    index: number;
    selectedOptionId?: string | null;
    canSelect?: boolean;
    onSelectOption?: (tripId: string, optionId: string) => void;
  } = $props();

  const heading = $derived(tripHeading(trip, index));
  const destinationList = $derived(
    (trip.destinations ?? [])
      .map((dest) => dest.name.trim())
      .filter(Boolean)
      .join(" → "),
  );
  const affectedReasons = $derived(formatAffectedReasons(trip));
  const comparisons = $derived(compareTripOptions(trip.options));
  const optionItems = $derived(
    trip.options.map((option) => {
      const comparison = comparisons.get(option.id);
      return {
        option,
        title: optionTitle(trip, option),
        agentReason: option.summary.trim(),
        delta: comparison ? deltaBadge(comparison) : null,
        selected: isSavedDecision(option.id) || isOwnerChoice(option.id),
        scenarios: [
          { label: "Semua ikut", data: option.cash_simulation.all_join, highlight: false },
          { label: "Campuran perkiraan", data: option.cash_simulation.mixed, highlight: true },
          { label: "Semua refund", data: option.cash_simulation.all_refund, highlight: false },
        ] as Array<{ label: string; data: CashScenario; highlight: boolean }>,
      };
    }),
  );

  function isSavedDecision(optionId: string): boolean {
    return trip.decision === optionId;
  }

  function isOwnerChoice(optionId: string): boolean {
    return canSelect && selectedOptionId === optionId;
  }

  function optionBadgeTone(kind: TripOptionKind): "success" | "info" | "warning" | "danger" {
    switch (kind) {
      case "swap_vessel":
        return "success";
      case "reroute":
        return "info";
      case "postpone":
        return "warning";
      case "cancel":
        return "danger";
    }
  }

  function deltaBadge(
    comparison: OptionCashComparison,
  ): { label: string; className: string } | null {
    switch (comparison.status) {
      case "single":
        return null;
      case "equal":
        return {
          label: "Beban kas sama",
          className: "bg-[#f1f5f9] text-[var(--ss-muted)]",
        };
      case "lowest":
        return {
          label: "Terhemat",
          className: "bg-[#e7f5ec] text-[#216843]",
        };
      case "higher":
        return {
          label: `+${formatRupiah(comparison.delta)} vs terhemat`,
          className: "bg-[#fff4de] text-[#92400e]",
        };
    }
  }
</script>

<Card class="!p-0 overflow-hidden">
  <div class="border-b border-[var(--ss-line)] px-4 py-3 sm:px-5 sm:py-3.5">
    <div class="flex items-start gap-3">
      <div
        class="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--ss-radius-control)] bg-[var(--ss-mint)] text-[var(--ss-ocean)]"
      >
        <DashboardIcon name="ship" size={18} />
      </div>
      <div class="min-w-0 flex-1">
        {#if trip.route_name?.trim()}
          <p class="text-[11px] font-semibold text-[var(--ss-muted)]">Rute</p>
        {/if}
        <h3 class="text-sm font-bold text-[var(--ss-coastal)]">
          {heading}
        </h3>
        <div class="mt-0.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-[var(--ss-muted)]">
          {#if trip.route_name?.trim() && destinationList}
            <span>Destinasi: <strong class="font-medium text-[var(--ss-coastal)]">{destinationList}</strong></span>
          {/if}
          {#if trip.vessel_name}
            <span>Kapal: <strong class="font-medium text-[var(--ss-coastal)]">{trip.vessel_name}</strong></span>
          {/if}
          {#if typeof trip.participant_count === "number"}
            <span class="tabular-nums">
              <strong class="font-medium text-[var(--ss-coastal)]">{trip.participant_count}</strong> Peserta
            </span>
          {/if}
          <span class="tabular-nums">
            Berangkat: {formatDateTimeId(trip.departure_at)}
          </span>
        </div>

        {#if affectedReasons.length > 0}
          <div class="mt-2 rounded-[var(--ss-radius-control)] border border-[#f5dfa6] bg-[#fffbeb] px-3 py-1.5 text-xs text-[#92400e]">
            <span class="font-semibold">Alasan terdampak:</span>
            <span>{affectedReasons.join(" · ")}</span>
          </div>
        {/if}
      </div>
    </div>
  </div>

  {#if trip.options.length === 0}
    <div class="px-4 py-5 text-xs text-[var(--ss-muted)] sm:px-5">
      Belum ada Opsi Trip yang dihasilkan agen untuk Trip ini.
    </div>
  {:else}
    <div
      class="p-3.5 sm:p-4"
      role={canSelect ? "radiogroup" : "group"}
      aria-label={canSelect
        ? `Pilihan Opsi Trip untuk ${heading}`
        : `Daftar Opsi Trip untuk ${heading}`}
    >
      <div class="mb-2 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--ss-muted)]">
        <span class="font-semibold text-[var(--ss-coastal)]">
          Perbandingan {trip.options.length} Opsi Trip
        </span>
        <span>Skenario campuran perkiraan · selisih terhadap opsi terhemat</span>
      </div>

      <div class="divide-y divide-[var(--ss-line)] overflow-hidden rounded-[14px] border border-[var(--ss-line)] bg-white">
        <!-- Header kolom perbandingan sejajar untuk layar >= 768 px -->
        <div
          class="hidden border-b border-[var(--ss-line)] bg-[var(--ss-warm)] px-4 py-2 text-[11px] font-semibold text-[var(--ss-muted)] md:grid md:grid-cols-[minmax(0,1.55fr)_repeat(3,minmax(0,0.75fr))] md:items-center md:gap-3"
        >
          <span>Opsi Trip</span>
          <span class="text-right">Kas ditahan</span>
          <span class="text-right">Kas keluar</span>
          <span class="text-right">Biaya Vendor hangus</span>
        </div>

        {#each optionItems as { option, title, agentReason, delta, selected, scenarios } (option.id)}
          <div
            class="px-3.5 py-3 transition-colors md:px-4 {selected
              ? 'bg-[#eef7f5] shadow-[inset_3px_0_0_0_var(--ss-ocean)]'
              : 'bg-white'}"
          >
            <div class="md:grid md:grid-cols-[minmax(0,1.55fr)_repeat(3,minmax(0,0.75fr))] md:items-start md:gap-3">
              <!-- Identitas opsi -->
              <div class="flex items-start gap-2.5">
                {#if canSelect}
                  <input
                    type="radio"
                    name="decision-{trip.trip_id}"
                    id="option-{option.id}"
                    checked={isOwnerChoice(option.id)}
                    onchange={() => onSelectOption?.(trip.trip_id, option.id)}
                    class="mt-1 h-4 w-4 shrink-0 cursor-pointer accent-[var(--ss-ocean)]"
                  />
                {:else if isSavedDecision(option.id)}
                  <span
                    class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[var(--ss-ocean)] text-white"
                    title="Keputusan Trip disahkan"
                  >
                    <DashboardIcon name="check" size={12} />
                  </span>
                {/if}

                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center justify-between gap-1.5">
                    <div class="flex flex-wrap items-center gap-1.5">
                      <Badge tone={optionBadgeTone(option.kind)} glyph="dot">
                        {optionKindLabel(option.kind)}
                      </Badge>

                      {#if isSavedDecision(option.id)}
                        <span class="text-[11px] font-semibold text-[var(--ss-ocean)]">
                          Disahkan
                        </span>
                      {:else if isOwnerChoice(option.id)}
                        <span class="text-[11px] font-semibold text-[var(--ss-ocean)]">
                          Dipilih
                        </span>
                      {/if}
                    </div>

                    {#if delta}
                      <span
                        class="inline-flex items-center rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums {delta.className}"
                      >
                        {delta.label}
                      </span>
                    {/if}
                  </div>

                  {#if canSelect}
                    <label
                      for="option-{option.id}"
                      class="mt-1 block cursor-pointer text-sm font-semibold leading-snug text-[var(--ss-coastal)]"
                    >
                      {title}
                    </label>
                  {:else}
                    <p class="mt-1 text-sm font-semibold leading-snug text-[var(--ss-coastal)]">
                      {title}
                    </p>
                  {/if}

                  {#if agentReason}
                    <p class="mt-0.5 line-clamp-1 text-[11px] text-[var(--ss-muted)]" title={agentReason}>
                      {agentReason}
                    </p>
                  {/if}
                </div>
              </div>

              <!-- Ringkasan kas sejajar kolom (desktop) / daftar vertikal tanpa geser (mobile 375 px) -->
              <div class="mt-2.5 space-y-1 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)]/75 px-3 py-2 text-xs tabular-nums md:contents">
                <div class="flex items-baseline justify-between gap-2 md:block md:pt-1 md:text-right">
                  <span class="text-[11px] text-[var(--ss-muted)] md:hidden">Kas ditahan</span>
                  <span class="font-semibold text-[var(--ss-coastal)]">
                    {formatRupiah(option.cash_simulation.mixed.held)}
                  </span>
                </div>
                <div class="flex items-baseline justify-between gap-2 md:block md:pt-1 md:text-right">
                  <span class="text-[11px] text-[var(--ss-muted)] md:hidden">Kas keluar</span>
                  <span class="font-semibold text-[var(--ss-coastal)]">
                    {formatRupiah(option.cash_simulation.mixed.out)}
                  </span>
                </div>
                <div class="flex items-baseline justify-between gap-2 md:block md:pt-1 md:text-right">
                  <span class="text-[11px] text-[var(--ss-muted)] md:hidden">Biaya Vendor hangus</span>
                  <span class="font-semibold text-[var(--ss-coastal)]">
                    {formatRupiah(option.cash_simulation.mixed.vendor_lost)}
                  </span>
                </div>
              </div>
            </div>

            <!-- Rincian 3 skenario & catatan lengkap agen (collapsible, tanpa geser samping di 375 px) -->
            <details class="scenario-details mt-2 {canSelect || isSavedDecision(option.id) ? 'md:pl-6' : ''}">
              <summary
                class="inline-flex cursor-pointer list-none items-center gap-1.5 rounded-md py-0.5 text-xs font-semibold text-[var(--ss-ocean)] hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--ss-ocean)]"
              >
                <span class="scenario-chevron" aria-hidden="true">▸</span>
                <span>Rincian 3 skenario</span>
              </summary>

              {#if agentReason}
                <p class="mt-1.5 text-xs leading-relaxed text-[var(--ss-muted)]">
                  {agentReason}
                </p>
              {/if}

              <div class="mt-2 overflow-hidden rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white text-xs tabular-nums">
                <div
                  class="hidden border-b border-[var(--ss-line)] bg-[var(--ss-warm)] px-3 py-1.5 text-[11px] font-semibold text-[var(--ss-muted)] sm:grid sm:grid-cols-[minmax(0,1.25fr)_repeat(3,minmax(0,1fr))] sm:gap-2"
                >
                  <span>Skenario</span>
                  <span class="text-right">Kas ditahan</span>
                  <span class="text-right">Kas keluar</span>
                  <span class="text-right">Biaya Vendor hangus</span>
                </div>

                <div class="divide-y divide-[var(--ss-line)]">
                  {#each scenarios as row (row.label)}
                    <div
                      class="px-3 py-2 sm:grid sm:grid-cols-[minmax(0,1.25fr)_repeat(3,minmax(0,1fr))] sm:items-center sm:gap-2 {row.highlight
                        ? 'bg-[var(--ss-warm)]/60 font-semibold text-[var(--ss-coastal)]'
                        : 'text-[var(--ss-coastal)]'}"
                    >
                      <p class="mb-1 text-xs sm:mb-0 {row.highlight ? 'font-semibold text-[var(--ss-coastal)]' : 'font-medium text-[var(--ss-muted)]'}">
                        {row.label}
                      </p>
                      <div class="flex items-baseline justify-between gap-2 sm:block sm:text-right">
                        <span class="text-[11px] font-normal text-[var(--ss-muted)] sm:hidden">Kas ditahan</span>
                        <span>{formatRupiah(row.data.held)}</span>
                      </div>
                      <div class="flex items-baseline justify-between gap-2 sm:block sm:text-right">
                        <span class="text-[11px] font-normal text-[var(--ss-muted)] sm:hidden">Kas keluar</span>
                        <span>{formatRupiah(row.data.out)}</span>
                      </div>
                      <div class="flex items-baseline justify-between gap-2 sm:block sm:text-right">
                        <span class="text-[11px] font-normal text-[var(--ss-muted)] sm:hidden">Biaya Vendor hangus</span>
                        <span>{formatRupiah(row.data.vendor_lost)}</span>
                      </div>
                    </div>
                  {/each}
                </div>
              </div>
            </details>
          </div>
        {/each}
      </div>

      <p class="mt-2.5 text-[11px] leading-relaxed text-[var(--ss-muted)]">
        <strong class="font-medium text-[var(--ss-coastal)]">Selisih beban kas</strong> dihitung dari kas keluar + Biaya Vendor hangus pada skenario campuran perkiraan.
        <strong class="font-medium text-[var(--ss-coastal)]">Kas ditahan:</strong> uang Peserta di Operator (ikut atau voucher).
        Nominal dihitung otomatis dari Kebijakan Pembatalan.
      </p>
    </div>
  {/if}
</Card>

<style>
  .scenario-details summary::-webkit-details-marker {
    display: none;
  }

  .scenario-chevron {
    display: inline-block;
    transition: transform var(--ss-motion, 200ms ease);
  }

  .scenario-details[open] .scenario-chevron {
    transform: rotate(90deg);
  }
</style>
