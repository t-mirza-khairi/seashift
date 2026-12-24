<script lang="ts">
  import Badge from "../../components/ui/Badge.svelte";
  import Card from "../../components/ui/Card.svelte";
  import { caseStatusLabel, caseStatusTone, triggerKindLabel } from "../../lib/caseLabels";
  import { formatWib } from "../../lib/format";
  import { demoCases } from "../../lib/mocks/cases";
  import { follow, routes } from "../../lib/config/navigation";

  let { mode, filter = "all", onNavigate }: {
    mode: "live" | "demo";
    /** approval: hanya Kasus yang menunggu tindakan Owner. */
    filter?: "all" | "approval";
    onNavigate: (path: string) => void;
  } = $props();

  const items = $derived(
    demoCases
      .map(entry => entry.item)
      .filter(item => filter === "all" || item.status === "submitted" || item.status === "needs_manual_handling"),
  );
</script>

{#if mode === "live"}
  <Card>
    <p role="status">Daftar Kasus belum tersedia dari server.</p>
    <p class="mt-2 text-sm text-[var(--ss-muted)]">
      Kasus dari Simulasi Badai tetap bisa dibuka lewat halaman yang muncul setelah simulasi dijalankan.
    </p>
  </Card>
{:else if items.length === 0}
  <Card><p>Tidak ada Kasus yang perlu ditinjau.</p></Card>
{:else}
  <Card class="divide-y divide-[var(--ss-line)]">
    {#each items as item (item.id)}
      <a class="flex flex-wrap items-center justify-between gap-3 py-4"
        href={routes["pusat-ai"] + "/" + item.id} onclick={(event) => follow(event, onNavigate)}>
        <span class="min-w-0 font-semibold">
          {triggerKindLabel(item.trigger_kind)}
          <small class="block font-normal text-[var(--ss-muted)]">
            {item.id} · {item.trip_count} Trip · {formatWib(item.created_at)}
          </small>
        </span>
        <Badge tone={caseStatusTone(item.status)}>{caseStatusLabel(item.status)}</Badge>
      </a>
    {/each}
  </Card>
{/if}
