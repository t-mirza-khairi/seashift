<!--
  TripOptionCard.svelte
  Menampilkan satu Trip Terdampak beserta pilihan Opsi Trip dan Simulasi Kas read-only.
  Nominal ditampilkan sebagai teks terkunci tanpa input agar tidak bisa diubah manual.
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
  <div
    class="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--ss-line)] px-5 py-4"
  >
    <div class="flex items-center gap-3">
      <div
        class="flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--ss-radius-control)] bg-[var(--ss-mint)] text-[var(--ss-ocean)]"
      >
        <DashboardIcon name="ship" size={18} />
      </div>
      <div>
        <h3 class="text-sm font-bold text-[var(--ss-coastal)]">
          Trip Terdampak #{index + 1}
        </h3>
        <p class="mt-0.5 text-xs text-[var(--ss-muted)] tabular-nums">
          Keberangkatan awal: {formatDateTimeId(trip.departure_at)}
        </p>
      </div>
    </div>

    <Badge tone="neutral">Nominal terkunci (read-only)</Badge>
  </div>

  {#if trip.options.length === 0}
    <div class="px-5 py-6 text-xs text-[var(--ss-muted)]">
      Belum ada Opsi Trip yang dihasilkan agen untuk Trip ini.
    </div>
  {:else}
    <div class="space-y-3 p-5" role="radiogroup" aria-label="Pilihan Opsi Trip">
      {#each trip.options as option (option.id)}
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
                    {option.summary}
                  </label>
                {:else}
                  <p class="mt-1.5 text-sm font-semibold text-[var(--ss-coastal)]">
                    {option.summary}
                  </p>
                {/if}

                {#if option.new_departure_at}
                  <p class="mt-1 text-xs text-[var(--ss-muted)] tabular-nums">
                    Jadwal baru: {formatDateTimeId(option.new_departure_at)}
                  </p>
                {/if}
              </div>
            </div>
          </div>

          <!-- Simulasi Kas (nominal read-only, tidak bisa diedit) -->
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
    </div>
  {/if}
</Card>
