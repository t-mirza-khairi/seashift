<script lang="ts">
  import Badge from "../../components/ui/Badge.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Card from "../../components/ui/Card.svelte";
  import TripOptionCard from "../../components/cases/TripOptionCard.svelte";
  import AgentTracePanel from "../../components/cases/AgentTracePanel.svelte";
  import { caseStatusGlyph, caseStatusLabel, caseStatusTone, isUuid } from "../../lib/caseLabels";
  import { formatWib } from "../../lib/format";
  import { getCaseDetail, type CaseDetail } from "../../lib/api/cases";
  import { ApiError } from "../../lib/api/client";
  import type { UserRole } from "../../lib/api/auth";
  import { nextCaseStep } from "../../lib/approval";
  import { follow, routes } from "../../lib/config/navigation";

  let { caseId, role, onNavigate, onOpenApproval }: {
    caseId: string;
    role: UserRole;
    onNavigate: (path: string) => void;
    onOpenApproval: (caseId: string) => void;
  } = $props();

  const validId = $derived(isUuid(caseId));
  let loading = $state(false);
  let detail = $state<CaseDetail | null>(null);
  let detailUnavailable = $state(false);
  let error = $state<string | null>(null);
  let refreshing: AbortController | undefined;
  const nextStep = $derived(detail ? nextCaseStep(role, detail) : null);

  $effect(() => {
    if (!validId) {
      detail = null;
      return;
    }
    const controller = new AbortController();
    loading = true;
    detail = null;
    detailUnavailable = false;
    error = null;

    getCaseDetail(caseId, controller.signal)
      .then((res) => {
        detail = res.data;
      })
      .catch((e) => {
        if (e instanceof ApiError && e.code === "aborted") return;
        if (e instanceof ApiError && (e.status === 404 || e.status === 405 || e.status === 501)) {
          detailUnavailable = true;
        } else {
          error = e instanceof ApiError ? e.message : "Gagal memuat detail Kasus.";
        }
      })
      .finally(() => {
        loading = false;
      });

    return () => {
      controller.abort();
      refreshing?.abort();
    };
  });

  // Detail lama tetap tampil selama dan bila pengambilan ulang gagal.
  async function refresh() {
    if (!detail) return;
    refreshing?.abort();
    const controller = (refreshing = new AbortController());
    try {
      const res = await getCaseDetail(caseId, controller.signal);
      if (!controller.signal.aborted) detail = res.data;
    } catch {
      // Event status atau sambungan ulang berikutnya mencoba lagi.
    }
  }
</script>

{#if !validId}
  <h1 class="text-2xl font-bold">Kasus tidak ditemukan</h1>
  <Card>
    <p>Kasus yang diminta tidak valid.</p>
    <a class="mt-3 inline-block font-semibold text-[var(--ss-ocean)]" href={routes["pusat-ai"]}
      onclick={(event) => follow(event, onNavigate)}>Lihat daftar Kasus</a>
  </Card>
{:else if detail}
  <header class="grid gap-2">
    <h1 class="text-2xl font-bold">Detail Kasus</h1>
    <div class="flex flex-wrap items-center gap-2 text-sm text-[var(--ss-muted)]">
      <Badge tone={caseStatusTone(detail.status)} glyph={caseStatusGlyph(detail.status)}>{caseStatusLabel(detail.status)}</Badge>
      <span>{detail.trips.length} Trip</span>
    </div>
    {#if detail.response_deadline}
      <p class="text-sm">Tenggat Jawaban: <strong>{formatWib(detail.response_deadline)}</strong></p>
    {/if}
  </header>

  {#if nextStep}
    <Card>
      <h2 class="text-sm font-semibold">Langkah berikutnya</h2>
      <div class="mt-1 flex flex-wrap items-center justify-between gap-3">
        <p role="status" class="text-sm">{nextStep.text}</p>
        {#if nextStep.target === "persetujuan"}
          <Button onclick={() => onOpenApproval(caseId)}>{nextStep.label}</Button>
        {:else if nextStep.target === "outbox"}
          <a class="text-sm font-semibold text-[var(--ss-ocean)]" href={routes.outbox}
            onclick={(event) => follow(event, onNavigate)}>{nextStep.label}</a>
        {/if}
      </div>
    </Card>
  {/if}

  {#if detail.status === "needs_manual_handling"}
    <div role="alert" class="manual">
      <strong>Perlu Penanganan Manual</strong>
      <p>Agen tidak dapat menyelesaikan Kasus ini. Kasus diserahkan sepenuhnya kepada tim Operator.</p>
    </div>
  {/if}

  {#each detail.trips as trip, i (trip.trip_id)}
    <Card>
      <h2 class="font-semibold">Trip #{i + 1}</h2>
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

  <AgentTracePanel {caseId} onChange={refresh} />
{:else}
  <h1 class="text-2xl font-bold">Kasus</h1>
  {#if loading}
    <Card><p role="status">Memuat detail Kasus…</p></Card>
  {:else if error}
    <Card><p role="alert">{error}</p></Card>
  {:else if detailUnavailable}
    <Card>
      <p role="status">Kasus aktif di server.</p>
      <p class="mt-2 text-sm text-[var(--ss-muted)]">
        Aktivitas agen berjalan langsung di bawah ini. Ringkasan Trip Terdampak dan Opsi Trip akan tampil setelah endpoint detail Kasus tersedia.
      </p>
    </Card>
  {/if}
  <AgentTracePanel {caseId} onChange={refresh} />
{/if}

<style>
  .manual {
    padding: 14px 16px;
    border: 1px solid var(--ss-danger);
    border-radius: 12px;
    background: #fdecec;
  }
</style>
