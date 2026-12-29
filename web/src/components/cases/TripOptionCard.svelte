<script lang="ts">
  import Badge from "../ui/Badge.svelte";
  import CashSimulationTable from "./CashSimulationTable.svelte";
  import { tripOptionKindLabel } from "../../lib/caseLabels";
  import { formatWib } from "../../lib/format";
  import type { TripOption } from "../../lib/api/cases";

  let { option, chosen = false }: { option: TripOption; chosen?: boolean } = $props();
</script>

<article class={["option", { chosen }]}>
  <div class="flex flex-wrap items-center gap-2">
    <Badge tone={option.kind === "cancel" ? "danger" : "info"} glyph="dot">{tripOptionKindLabel(option.kind)}</Badge>
    {#if chosen}<Badge tone="success">Keputusan Trip</Badge>{/if}
  </div>
  <p class="mt-2 break-words">{option.summary}</p>
  {#if option.new_departure_at}
    <p class="mt-1 text-sm text-[var(--ss-muted)]">Jadwal baru: {formatWib(option.new_departure_at)}</p>
  {/if}
  <div class="mt-3">
    <CashSimulationTable simulation={option.cash_simulation} />
  </div>
</article>

<style>
  .option {
    min-width: 0;
    padding: 14px;
    border: 1px solid var(--ss-line);
    border-radius: 12px;
  }
  .option.chosen {
    border-color: var(--ss-success);
  }
</style>
