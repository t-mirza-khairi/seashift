<!--
  TripOptionCard.svelte
  Menampilkan identitas satu Trip Terdampak, alasan terdampak, Opsi Trip, dan Simulasi Kas.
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
    type TripOptionKind,
  } from "../../lib/api/cases";
  import {
    formatAffectedReasons,
    optionTitle,
    tripHeading,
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
  const optionItems = $derived(
    trip.options.map((option) => ({
      option,
      title: optionTitle(trip, option),
      agentReason: option.summary.trim(),
    })),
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
</script>

<Card class="!p-0 overflow-hidden">
  <div class="border-b border-[var(--ss-line)] px-5 py-4">
    <div class="flex items-start gap-3">
      <div
        class="mt-0.5 flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--ss-radius-control)] bg-[var(--ss-mint)] text-[var(--ss-ocean)]"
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
        <div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-[var(--ss-muted)]">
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
          <div class="mt-2.5 rounded-[var(--ss-radius-control)] border border-[#f5dfa6] bg-[#fffbeb] px-3 py-2 text-xs text-[#92400e]">
            <span class="font-semibold">Alasan terdampak:</span>
            <span>{affectedReasons.join(" · ")}</span>
          </div>
        {/if}
      </div>
    </div>
  </div>

  {#if trip.options.length === 0}
    <div class="px-5 py-6 text-xs text-[var(--ss-muted)]">
      Belum ada Opsi Trip yang dihasilkan agen untuk Trip ini.
    </div>
  {:else}
    <div class="space-y-3 p-5" role="radiogroup" aria-label="Pilihan Opsi Trip {heading}">
      {#each optionItems as { option, title, agentReason } (option.id)}
        <div
          class="rounded-[16px] border p-4 transition-colors {isSavedDecision(option.id) ||
          isOwnerChoice(option.id)
            ? 'border-[var(--ss-ocean)] bg-[#eef7f5] ring-1 ring-[var(--ss-ocean)]/20'
            : 'border-[var(--ss-line)] bg-white'}"
        >
          <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div class="flex items-start gap-3">
              {#if canSelect}
                <input
                  type="radio"
                  name="decision-{trip.trip_id}"
                  id="option-{option.id}"
                  checked={isOwnerChoice(option.id)}
                  onchange={() => onSelectOption?.(trip.trip_id, option.id)}
                  class="mt-1 h-4 w-4 cursor-pointer accent-[var(--ss-ocean)]"
                />
              {:else if isSavedDecision(option.id)}
                <span
                  class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[var(--ss-ocean)] text-white"
                  title="Keputusan Trip disahkan"
                >
                  <DashboardIcon name="check" size={12} />
                </span>
              {/if}

              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-2">
                  <Badge tone={optionBadgeTone(option.kind)} glyph="dot">
                    {optionKindLabel(option.kind)}
                  </Badge>

                  {#if isSavedDecision(option.id)}
                    <span class="text-[11px] font-semibold text-[var(--ss-ocean)]">
                      Keputusan Trip disahkan
                    </span>
                  {:else if isOwnerChoice(option.id)}
                    <span class="text-[11px] font-semibold text-[var(--ss-ocean)]">
                      Dipilih Owner
                    </span>
                  {/if}
                </div>

                {#if canSelect}
                  <label
                    for="option-{option.id}"
                    class="mt-1.5 block cursor-pointer text-sm font-semibold text-[var(--ss-coastal)]"
                  >
                    {title}
                  </label>
                {:else}
                  <p class="mt-1.5 text-sm font-semibold text-[var(--ss-coastal)]">
                    {title}
                  </p>
                {/if}

                {#if agentReason}
                  <p class="mt-1 text-xs leading-relaxed text-[var(--ss-muted)]">
                    {agentReason}
                  </p>
                {/if}
              </div>
            </div>
          </div>

          <!-- Simulasi Kas berdasarkan Kebijakan Pembatalan -->
          <div class="mt-4 overflow-x-auto rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white">
            <table class="w-full min-w-[440px] text-left text-xs">
              <thead>
                <tr class="border-b border-[var(--ss-line)] bg-[var(--ss-warm)] text-[var(--ss-muted)]">
                  <th class="px-3 py-2 font-semibold">Simulasi Kas</th>
                  <th class="px-3 py-2 text-right font-semibold">Kas ditahan</th>
                  <th class="px-3 py-2 text-right font-semibold">Kas keluar</th>
                  <th class="px-3 py-2 text-right font-semibold">Biaya Vendor hangus</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-[var(--ss-line)] tabular-nums text-[var(--ss-coastal)]">
                <tr>
                  <td class="px-3 py-2 font-medium text-[var(--ss-muted)]">Semua ikut</td>
                  <td class="px-3 py-2 text-right">
                    {formatRupiah(option.cash_simulation.all_join.held)}
                  </td>
                  <td class="px-3 py-2 text-right">
                    {formatRupiah(option.cash_simulation.all_join.out)}
                  </td>
                  <td class="px-3 py-2 text-right">
                    {formatRupiah(option.cash_simulation.all_join.vendor_lost)}
                  </td>
                </tr>
                <tr class="bg-[var(--ss-warm)]/60">
                  <td class="px-3 py-2 font-medium text-[var(--ss-coastal)]">Campuran perkiraan</td>
                  <td class="px-3 py-2 text-right font-semibold">
                    {formatRupiah(option.cash_simulation.mixed.held)}
                  </td>
                  <td class="px-3 py-2 text-right font-semibold">
                    {formatRupiah(option.cash_simulation.mixed.out)}
                  </td>
                  <td class="px-3 py-2 text-right font-semibold">
                    {formatRupiah(option.cash_simulation.mixed.vendor_lost)}
                  </td>
                </tr>
                <tr>
                  <td class="px-3 py-2 font-medium text-[var(--ss-muted)]">Semua refund</td>
                  <td class="px-3 py-2 text-right">
                    {formatRupiah(option.cash_simulation.all_refund.held)}
                  </td>
                  <td class="px-3 py-2 text-right">
                    {formatRupiah(option.cash_simulation.all_refund.out)}
                  </td>
                  <td class="px-3 py-2 text-right">
                    {formatRupiah(option.cash_simulation.all_refund.vendor_lost)}
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      {/each}

      <p class="text-[11px] leading-relaxed text-[var(--ss-muted)]">
        <strong class="font-medium text-[var(--ss-coastal)]">Kas ditahan:</strong> uang Peserta yang tetap di Operator (ikut atau voucher).
        <strong class="font-medium text-[var(--ss-coastal)]">Kas keluar:</strong> refund dan biaya tambahan Rute.
        <strong class="font-medium text-[var(--ss-coastal)]">Biaya Vendor hangus:</strong> biaya pihak ketiga yang tidak bisa ditarik.
        Nominal dihitung otomatis dari Kebijakan Pembatalan.
      </p>
    </div>
  {/if}
</Card>
