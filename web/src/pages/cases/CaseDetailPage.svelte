<script lang="ts">
  import Badge from "../../components/ui/Badge.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Card from "../../components/ui/Card.svelte";
  import TripOptionCard from "../../components/cases/TripOptionCard.svelte";
  import AgentTracePanel from "../../components/cases/AgentTracePanel.svelte";
  import CaseOutcomeCard from "../../components/cases/CaseOutcomeCard.svelte";
  import { caseCode, caseStatusGlyph, caseStatusLabel, caseStatusTone, isUuid } from "../../lib/caseLabels";
  import { redraftStartedAt } from "../../lib/caseTrace";
  import { isOutcomeVisible } from "../../lib/caseOutcome";
  import { formatWib } from "../../lib/format";
  import { getCaseDetail, type CaseDetail, type CaseStatus } from "../../lib/api/cases";
  import type { TraceStep } from "../../lib/types/cases";
  import { ApiError } from "../../lib/api/client";
  import type { UserRole } from "../../lib/api/auth";
  import { formatAffectedReasons, nextCaseStep, tripHeading } from "../../lib/approval";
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
  let notFound = $state(false);
  let detailUnavailable = $state(false);
  let error = $state<string | null>(null);
  let traceSteps = $state<TraceStep[]>([]);
  let liveStatus = $state<CaseStatus | null>(null);
  let refreshing: AbortController | undefined;
  const effectiveStatus = $derived(liveStatus ?? detail?.status ?? null);
  const redraftSince = $derived(
    effectiveStatus ? redraftStartedAt(traceSteps, effectiveStatus) : null,
  );
  const nextStep = $derived(
    detail && effectiveStatus ? nextCaseStep(role, { ...detail, status: effectiveStatus }) : null,
  );
  const tripCards = $derived(
    (detail?.trips ?? []).map((trip, i) => ({
      trip,
      hasRouteName: Boolean(trip.route_name?.trim()),
      heading: tripHeading(trip, i),
      destinationList: (trip.destinations ?? [])
        .map((dest) => dest.name.trim())
        .filter(Boolean)
        .join(" → "),
      affectedReasons: formatAffectedReasons(trip),
    })),
  );

  $effect(() => {
    detail = null;
    notFound = false;
    detailUnavailable = false;
    error = null;
    traceSteps = [];
    liveStatus = null;
    if (!validId) return;

    const controller = new AbortController();
    loading = true;

    getCaseDetail(caseId, controller.signal)
      .then((res) => {
        detail = res.data;
      })
      .catch((e) => {
        if (e instanceof ApiError && e.code === "aborted") return;
        if (e instanceof ApiError && e.status === 404) {
          notFound = true;
        } else if (e instanceof ApiError && (e.status === 405 || e.status === 501)) {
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
  async function refresh(nextStatus?: CaseStatus) {
    if (nextStatus) liveStatus = nextStatus;
    if (!detail) return;
    refreshing?.abort();
    const controller = (refreshing = new AbortController());
    try {
      const res = await getCaseDetail(caseId, controller.signal);
      if (!controller.signal.aborted) {
        detail = res.data;
        liveStatus = null;
      }
    } catch {
      // Event status atau sambungan ulang berikutnya mencoba lagi.
    }
  }
</script>

{#if !validId || notFound}
  <h1 class="text-2xl font-bold">Kasus tidak ditemukan</h1>
  <Card>
    <p>{validId ? "Kasus tidak ditemukan atau tidak tersedia untuk Operator ini." : "Kasus yang diminta tidak valid."}</p>
    <a class="mt-3 inline-flex min-h-[44px] items-center rounded-lg font-semibold text-[var(--ss-ocean)] hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[var(--ss-ocean)]" href={routes["pusat-ai"]}
      onclick={(event) => follow(event, onNavigate)}>Lihat daftar Kasus</a>
  </Card>
{:else if detail}
  <header class="grid gap-2">
    <h1 class="text-2xl font-bold">Kasus {caseCode(detail.id)}</h1>
    <div class="flex flex-wrap items-center gap-2 text-sm text-[var(--ss-muted)]">
      <Badge tone={caseStatusTone(effectiveStatus ?? detail.status)} glyph={caseStatusGlyph(effectiveStatus ?? detail.status)}>{caseStatusLabel(effectiveStatus ?? detail.status)}</Badge>
      <span>{detail.trips.length} Trip</span>
    </div>
    {#if detail.response_deadline}
      <p class="text-sm">Tenggat Jawaban: <strong>{formatWib(detail.response_deadline)}</strong></p>
    {/if}
  </header>

  {#if nextStep && !redraftSince}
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

  <!-- Hasil Kasus (#162): dimuat ulang saat status berganti, misalnya Menunggu Jawaban ke Selesai. -->
  {#if effectiveStatus && isOutcomeVisible(effectiveStatus)}
    {#key effectiveStatus}
      <CaseOutcomeCard {caseId} />
    {/key}
  {/if}

  {#if effectiveStatus === "needs_manual_handling"}
    <div role="alert" class="manual">
      <strong>Perlu Penanganan Manual</strong>
      <p>Agen tidak dapat menyelesaikan Kasus ini. Kasus diserahkan sepenuhnya kepada tim Operator.</p>
    </div>
  {:else if redraftSince}
    <div role="status" class="redraft">
      <strong>Agen sedang menyusun ulang Opsi Trip</strong>
      <p>Mulai {formatWib(redraftSince)}. Opsi Trip akan tampil setelah agen selesai menyimpan draf.</p>
    </div>
  {/if}

  {#each tripCards as { trip, hasRouteName, heading, destinationList, affectedReasons } (trip.trip_id)}
    <Card>
      <div class="min-w-0">
        {#if hasRouteName}
          <p class="text-xs font-semibold text-[var(--ss-muted)]">Rute</p>
        {/if}
        <h2 class="text-base font-semibold text-[var(--ss-coastal)] break-words">{heading}</h2>
        <div class="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-[var(--ss-muted)]">
          {#if hasRouteName && destinationList}
            <span class="break-words">Destinasi: <strong class="font-medium text-[var(--ss-coastal)]">{destinationList}</strong></span>
          {/if}
          {#if trip.vessel_name}
            <span class="break-words">Kapal: <strong class="font-medium text-[var(--ss-coastal)]">{trip.vessel_name}</strong></span>
          {/if}
          {#if typeof trip.participant_count === "number"}
            <span class="tabular-nums"><strong class="font-medium text-[var(--ss-coastal)]">{trip.participant_count}</strong> Peserta</span>
          {/if}
          <span class="tabular-nums">Berangkat {formatWib(trip.departure_at)}</span>
        </div>
        {#if affectedReasons.length > 0}
          <p class="mt-2.5 rounded-[var(--ss-radius-control)] border border-[#f5dfa6] bg-[#fffbeb] px-3 py-2 text-xs leading-relaxed text-[#92400e] break-words">
            <strong class="font-semibold">Alasan terdampak:</strong> {affectedReasons.join(" · ")}
          </p>
        {/if}
      </div>
      {#if trip.options.length === 0}
        <p class="mt-3 text-sm">
          {redraftSince
            ? `Agen sedang menyusun ulang Opsi Trip (mulai ${formatWib(redraftSince)}).`
            : "Belum ada Opsi Trip."}
        </p>
      {:else}
        <div class="mt-3 grid grid-cols-1 gap-3">
          {#each trip.options as option (option.id)}
            <TripOptionCard {option} chosen={trip.decision === option.id} />
          {/each}
        </div>
      {/if}
    </Card>
  {/each}

  <AgentTracePanel {caseId} onChange={refresh} onSteps={(steps) => (traceSteps = steps)} />
{:else}
  <h1 class="text-2xl font-bold">Kasus {caseCode(caseId)}</h1>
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
    <AgentTracePanel {caseId} onChange={refresh} />
  {/if}
{/if}

<style>
  .manual {
    padding: 14px 16px;
    border: 1px solid var(--ss-danger);
    border-radius: 12px;
    background: #fdecec;
  }
  .redraft {
    padding: 14px 16px;
    border: 1px solid var(--ss-info);
    border-radius: 12px;
    background: #eef7f8;
  }
</style>
