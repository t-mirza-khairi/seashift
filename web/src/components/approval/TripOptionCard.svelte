<!--
  TripOptionCard.svelte
  Menampilkan satu Trip Terdampak beserta pilihan Opsi Trip dan Simulasi Kas read-only.
  Nominal ditampilkan sebagai teks terkunci tanpa input agar tidak bisa diubah manual.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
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

  const shortTripCode = $derived(trip.trip_id.slice(0, 8).toUpperCase());

  function optionBadgeClass(kind: TripOptionKind): string {
    switch (kind) {
      case "swap_vessel":
        return "border-[#CCFBF1] bg-[#F0FDFA] text-[#115E59]";
      case "reroute":
        return "border-[#BAE6FD] bg-[#F0F9FF] text-[#0369A1]";
      case "postpone":
        return "border-[#FDE68A] bg-[#FFFBEB] text-[#92400E]";
      case "cancel":
        return "border-[#FECACA] bg-[#FEF2F2] text-[#B91C1C]";
    }
  }
</script>

<section
  aria-label="Trip Terdampak {index + 1}"
  class="rounded-xl border border-[#E5E7EB] bg-white"
>
  <div
    class="flex flex-wrap items-center justify-between gap-2 border-b border-[#E5E7EB] px-5 py-4"
  >
    <div class="flex items-center gap-3">
      <div
        class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] text-[#176B73]"
      >
        <DashboardIcon name="ship" size={18} />
      </div>
      <div>
        <h3 class="text-sm font-semibold text-[#0F172A]">
          Trip Terdampak #{index + 1}
          <span class="ml-1 font-mono text-xs font-normal text-[#64748B]">
            ({shortTripCode})
          </span>
        </h3>
        <p class="mt-0.5 text-xs text-[#64748B] tabular-nums">
          Keberangkatan awal: {formatDateTimeId(trip.departure_at)}
        </p>
      </div>
    </div>

    <span
      class="inline-flex items-center gap-1.5 rounded-full border border-[#E2E8F0] bg-[#F8FAFC] px-2.5 py-1 text-[11px] font-medium text-[#475569]"
    >
      Nominal terkunci (read-only)
    </span>
  </div>

  {#if trip.options.length === 0}
    <div class="px-5 py-6 text-xs text-[#64748B]">
      Belum ada Opsi Trip yang dihasilkan agen untuk Trip ini.
    </div>
  {:else}
    <div class="space-y-3 p-5" role="radiogroup" aria-label="Pilihan Opsi Trip">
      {#each trip.options as option (option.id)}
        <div
          class="rounded-xl border p-4 transition-colors {selectedOptionId === option.id
            ? 'border-[#176B73] bg-[#F0F7F7]/50 ring-1 ring-[#176B73]/20'
            : 'border-[#E5E7EB] bg-white'}"
        >
          <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
            <div class="flex items-start gap-3">
              {#if canSelect}
                <input
                  type="radio"
                  name="decision-{trip.trip_id}"
                  id="option-{option.id}"
                  checked={selectedOptionId === option.id}
                  onchange={() => onSelectOption?.(trip.trip_id, option.id)}
                  class="mt-1 h-4 w-4 cursor-pointer accent-[#176B73]"
                />
              {:else if selectedOptionId === option.id}
                <span
                  class="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[#176B73] text-white"
                  title="Keputusan Trip terpilih"
                >
                  <DashboardIcon name="check" size={12} />
                </span>
              {/if}

              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-2">
                  <span
                    class="inline-flex items-center rounded-md border px-2 py-0.5 text-[11px] font-semibold {optionBadgeClass(
                      option.kind,
                    )}"
                  >
                    {optionKindLabel(option.kind)}
                  </span>

                  {#if selectedOptionId === option.id}
                    <span class="text-[11px] font-semibold text-[#176B73]">
                      {trip.decision === option.id
                        ? "Keputusan Trip disahkan"
                        : "Dipilih Owner"}
                    </span>
                  {/if}
                </div>

                {#if canSelect}
                  <label
                    for="option-{option.id}"
                    class="mt-1.5 block cursor-pointer text-sm font-medium text-[#0F172A]"
                  >
                    {option.summary}
                  </label>
                {:else}
                  <p class="mt-1.5 text-sm font-medium text-[#0F172A]">
                    {option.summary}
                  </p>
                {/if}

                {#if option.new_departure_at}
                  <p class="mt-1 text-xs text-[#64748B] tabular-nums">
                    Jadwal baru: {formatDateTimeId(option.new_departure_at)}
                  </p>
                {/if}
              </div>
            </div>
          </div>

          <!-- Simulasi Kas (nominal read-only, tidak bisa diedit) -->
          <div class="mt-4 overflow-x-auto rounded-lg border border-[#E5E7EB] bg-white">
            <table class="w-full min-w-[440px] text-left text-xs">
              <thead>
                <tr class="border-b border-[#E5E7EB] bg-[#F8FAFC] text-[#64748B]">
                  <th class="px-3 py-2 font-semibold">Simulasi Kas</th>
                  <th class="px-3 py-2 text-right font-semibold">Kas ditahan</th>
                  <th class="px-3 py-2 text-right font-semibold">Kas keluar</th>
                  <th class="px-3 py-2 text-right font-semibold">Biaya Vendor hangus</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-[#F1F5F9] tabular-nums text-[#0F172A]">
                <tr>
                  <td class="px-3 py-2 font-medium text-[#334155]">Semua ikut</td>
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
                <tr class="bg-[#FAFAFA]">
                  <td class="px-3 py-2 font-medium text-[#334155]">Campuran perkiraan</td>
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
                  <td class="px-3 py-2 font-medium text-[#334155]">Semua refund</td>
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
</section>
