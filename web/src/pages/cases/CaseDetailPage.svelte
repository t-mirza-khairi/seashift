<script lang="ts">
  import Badge from "../../components/ui/Badge.svelte";
  import Card from "../../components/ui/Card.svelte";
  import TripOptionCard from "../../components/cases/TripOptionCard.svelte";
  import AgentTracePanel from "../../components/cases/AgentTracePanel.svelte";
  import { caseStatusLabel, caseStatusTone, isUuid, triggerKindLabel } from "../../lib/caseLabels";
  import { formatWib } from "../../lib/format";
  import { findDemoCase } from "../../lib/mocks/cases";
  import { follow, routes } from "../../lib/config/navigation";

  let { caseId, mode, onNavigate }: {
    caseId: string;
    mode: "live" | "demo";
    onNavigate: (path: string) => void;
  } = $props();

  // Demo hanya membaca mock. Live hanya menerima UUID; GET /api/cases/{id} belum ada di backend.
  const demo = $derived(mode === "demo" ? findDemoCase(caseId) : undefined);
  const pending = $derived(mode === "live" && isUuid(caseId));
</script>

{#if demo}
  <header class="grid gap-2">
    <h1 class="text-2xl font-bold">{triggerKindLabel(demo.item.trigger_kind)}</h1>
    <div class="flex flex-wrap items-center gap-2 text-sm text-[var(--ss-muted)]">
      <Badge tone={caseStatusTone(demo.detail.status)}>{caseStatusLabel(demo.detail.status)}</Badge>
      <Badge tone="info">Data simulasi</Badge>
      <span>{demo.item.id} · {demo.detail.trips.length} Trip · dibuka {formatWib(demo.item.created_at)}</span>
    </div>
    {#if demo.detail.response_deadline}
      <p class="text-sm">Tenggat Jawaban: <strong>{formatWib(demo.detail.response_deadline)}</strong></p>
    {/if}
  </header>

  {#if demo.detail.status === "needs_manual_handling"}
    <div role="alert" class="manual">
      <strong>Perlu Penanganan Manual</strong>
      <p>{demo.manualReason ?? "Agen tidak dapat menyelesaikan Kasus ini."} Kasus diserahkan sepenuhnya kepada tim Operator.</p>
    </div>
  {/if}

  <AgentTracePanel {caseId} mode="demo" />

  {#each demo.detail.trips as trip (trip.trip_id)}
    <Card>
      <h2 class="font-semibold">{demo.tripNames[trip.trip_id] ?? "Trip"}</h2>
      <p class="text-sm text-[var(--ss-muted)]">Berangkat {formatWib(trip.departure_at)}</p>
      {#if trip.options.length === 0}
        <p class="mt-3 text-sm">Belum ada Opsi Trip.</p>
      {:else}
        <div class="mt-3 grid gap-3">
          {#each trip.options as option (option.id)}
            <TripOptionCard {option} chosen={trip.decision === option.id} />
          {/each}
        </div>
      {/if}
    </Card>
  {/each}
{:else if pending}
  <h1 class="text-2xl font-bold">Kasus</h1>
  <Card>
    <p role="status">Detail Kasus belum tersedia dari server.</p>
    <p class="mt-2 text-sm text-[var(--ss-muted)]">
      Kasus dengan ID <code class="wrap-anywhere">{caseId}</code> sudah dibuka backend.
      Trip Terdampak dan Opsi Trip akan tampil setelah endpoint detail Kasus tersedia.
    </p>
  </Card>
  <AgentTracePanel {caseId} mode="live" />
{:else}
  <h1 class="text-2xl font-bold">Kasus tidak ditemukan</h1>
  <Card>
    <p>Kasus <code class="wrap-anywhere">{caseId}</code> tidak ada{mode === "demo" ? " di data simulasi" : ""}.</p>
    <a class="mt-3 inline-block font-semibold text-[var(--ss-ocean)]" href={routes["pusat-ai"]}
      onclick={(event) => follow(event, onNavigate)}>Lihat daftar Kasus</a>
  </Card>
{/if}

<style>
  .manual {
    padding: 14px 16px;
    border: 1px solid var(--ss-danger);
    border-radius: 12px;
    background: #fdecec;
  }
</style>
