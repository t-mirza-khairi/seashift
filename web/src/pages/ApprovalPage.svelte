<!--
  ApprovalPage.svelte
  Layar persetujuan Kasus untuk Owner (pilih Keputusan Trip, edit teks pesan, setujui/tolak)
  dan Admin Ops (ajukan Kasus draf ke Owner).
-->
<script lang="ts">
  import { onMount } from "svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import Card from "../components/ui/Card.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import { caseStatusGlyph } from "../lib/caseLabels";
  import Button from "../components/ui/Button.svelte";
  import TripOptionCard from "../components/approval/TripOptionCard.svelte";
  import ApprovalActionPanel from "../components/approval/ApprovalActionPanel.svelte";
  import type { AuthSession, UserRole } from "../lib/api/auth";
  import { ApiError } from "../lib/api/client";
  import {
    approveCase,
    caseStatusMeta,
    DEFAULT_MESSAGE_TEMPLATE,
    formatDateTimeId,
    getCaseDetail,
    listCases,
    rejectCase,
    submitCase,
    triggerKindLabel,
    type CaseDetail,
    type CaseStatus,
    type CaseSummary,
    type DataSource,
  } from "../lib/api/cases";

  let {
    session = null,
    role,
    initialCaseId = null,
  }: {
    session?: AuthSession | null;
    role?: UserRole;
    initialCaseId?: string | null;
  } = $props();

  type BadgeTone = "neutral" | "info" | "success" | "warning" | "danger";

  function statusTone(status: CaseStatus): BadgeTone {
    switch (status) {
      case "draft":
        return "neutral";
      case "submitted":
        return "warning";
      case "approved":
      case "awaiting_responses":
        return "info";
      case "done":
        return "success";
      case "rejected":
      case "needs_manual_handling":
        return "danger";
    }
  }

  let cases = $state<CaseSummary[]>([]);
  let selectedCaseId = $state<string | null>(null);
  let activeDetail = $state<CaseDetail | null>(null);
  let dataSource = $state<DataSource>("api");

  let loadingList = $state(true);
  let loadingDetail = $state(false);
  let submitting = $state(false);
  let errorMessage = $state<string | null>(null);
  let feedbackMessage = $state<string | null>(null);

  // Ikuti peran dari sesi atau pengalih peran demo di topbar V4.
  const effectiveRole = $derived<UserRole>(session?.user.role ?? role ?? "owner");

  let selectedDecisions = $state<Record<string, string>>({});
  let responseDeadlineInput = $state("");
  let messageTemplate = $state(DEFAULT_MESSAGE_TEMPLATE);

  const selectedSummary = $derived(
    cases.find((item) => item.id === selectedCaseId) ?? null,
  );

  const casesWithMeta = $derived(
    cases.map((item) => ({
      item,
      meta: caseStatusMeta(item.status),
    })),
  );

  const activeMeta = $derived(
    activeDetail ? caseStatusMeta(activeDetail.status) : null,
  );

  const totalTrips = $derived(activeDetail?.trips.length ?? 0);
  const decidedCount = $derived.by(() => {
    if (!activeDetail) return 0;
    return activeDetail.trips.filter((trip) =>
      Boolean(selectedDecisions[trip.trip_id]),
    ).length;
  });
  const allTripsDecided = $derived(totalTrips > 0 && decidedCount === totalTrips);

  const canOwnerSelectOptions = $derived(
    effectiveRole === "owner" &&
      activeDetail !== null &&
      (activeDetail.status === "draft" || activeDetail.status === "submitted"),
  );

  function toDatetimeLocalValue(iso: string | null): string {
    const base = iso ? new Date(iso) : new Date(Date.now() + 24 * 60 * 60 * 1000);
    if (Number.isNaN(base.getTime())) return "";
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${base.getFullYear()}-${pad(base.getMonth() + 1)}-${pad(base.getDate())}T${pad(base.getHours())}:${pad(base.getMinutes())}`;
  }

  function toIsoWithOffset(localValue: string): string {
    const date = new Date(localValue);
    if (Number.isNaN(date.getTime())) return localValue;
    return date.toISOString();
  }

  function hydrateFormFromDetail(detail: CaseDetail) {
    const nextDecisions: Record<string, string> = {};
    for (const trip of detail.trips) {
      if (trip.decision) {
        nextDecisions[trip.trip_id] = trip.decision;
      } else if (trip.options.length > 0) {
        nextDecisions[trip.trip_id] = trip.options[0].id;
      }
    }
    selectedDecisions = nextDecisions;
    responseDeadlineInput = toDatetimeLocalValue(detail.response_deadline);
    messageTemplate =
      detail.messages[0]?.body ?? DEFAULT_MESSAGE_TEMPLATE;
  }

  async function loadCaseDetailById(id: string) {
    loadingDetail = true;
    errorMessage = null;
    try {
      const result = await getCaseDetail(id);
      activeDetail = result.data;
      dataSource = result.source;
      hydrateFormFromDetail(result.data);
    } catch (error) {
      activeDetail = null;
      errorMessage =
        error instanceof ApiError
          ? error.message
          : "Gagal memuat detail Kasus.";
    } finally {
      loadingDetail = false;
    }
  }

  async function loadCasesList(preferredId?: string | null) {
    loadingList = true;
    errorMessage = null;
    try {
      const result = await listCases();
      cases = result.data;
      dataSource = result.source;

      const targetId =
        (preferredId && result.data.some((c) => c.id === preferredId)
          ? preferredId
          : null) ??
        (selectedCaseId && result.data.some((c) => c.id === selectedCaseId)
          ? selectedCaseId
          : null) ??
        result.data[0]?.id ??
        null;

      selectedCaseId = targetId;
      if (targetId) {
        await loadCaseDetailById(targetId);
      } else {
        activeDetail = null;
      }
    } catch (error) {
      errorMessage =
        error instanceof ApiError
          ? error.message
          : "Gagal memuat daftar Kasus.";
    } finally {
      loadingList = false;
    }
  }

  function handleSelectCase(id: string) {
    if (id === selectedCaseId) return;
    selectedCaseId = id;
    feedbackMessage = null;
    void loadCaseDetailById(id);
  }

  function handleSelectOption(tripId: string, optionId: string) {
    selectedDecisions = {
      ...selectedDecisions,
      [tripId]: optionId,
    };
  }

  async function handleSubmitToOwner() {
    if (!activeDetail) return;
    submitting = true;
    errorMessage = null;
    feedbackMessage = null;
    try {
      const res = await submitCase(activeDetail.id);
      dataSource = res.source;
      feedbackMessage = "Kasus berhasil diajukan ke Owner.";
      await loadCasesList(activeDetail.id);
    } catch (error) {
      errorMessage =
        error instanceof ApiError
          ? error.message
          : "Gagal mengajukan Kasus ke Owner.";
    } finally {
      submitting = false;
    }
  }

  async function handleApprove() {
    if (!activeDetail || !allTripsDecided || !responseDeadlineInput) return;
    submitting = true;
    errorMessage = null;
    feedbackMessage = null;
    try {
      const decisions = activeDetail.trips.map((trip) => ({
        trip_id: trip.trip_id,
        trip_option_id: selectedDecisions[trip.trip_id],
      }));
      const res = await approveCase(activeDetail.id, {
        decisions,
        response_deadline: toIsoWithOffset(responseDeadlineInput),
        message_template: messageTemplate,
      });
      dataSource = res.source;
      feedbackMessage =
        "Kasus disetujui. Keputusan Trip dan nominal terkunci, pesan siap dikirim di Outbox.";
      await loadCasesList(activeDetail.id);
    } catch (error) {
      errorMessage =
        error instanceof ApiError
          ? error.message
          : "Gagal menyetujui Kasus.";
    } finally {
      submitting = false;
    }
  }

  async function handleReject(note: string) {
    if (!activeDetail) return;
    submitting = true;
    errorMessage = null;
    feedbackMessage = null;
    try {
      const res = await rejectCase(activeDetail.id, { note });
      dataSource = res.source;
      feedbackMessage =
        res.data.status === "needs_manual_handling"
          ? "Kasus ditolak kedua kalinya dan dipindahkan ke Perlu Penanganan Manual."
          : "Kasus ditolak dengan catatan. Agen dapat menyusun ulang Opsi Trip.";
      await loadCasesList(activeDetail.id);
    } catch (error) {
      errorMessage =
        error instanceof ApiError ? error.message : "Gagal menolak Kasus.";
    } finally {
      submitting = false;
    }
  }

  onMount(() => {
    void loadCasesList(initialCaseId);
  });
</script>

<div class="grid grid-cols-1 gap-5">
  <!-- Ringkasan & status sumber data -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <p class="text-sm text-[var(--ss-muted)]">
      Tinjau Opsi Trip, periksa Simulasi Kas terkunci, lalu ajukan atau sahkan Keputusan Trip.
    </p>
    <Badge tone={dataSource === "api" ? "success" : "info"}>
      {dataSource === "api" ? "Terhubung ke API" : "Data simulasi"}
    </Badge>
  </div>

  {#if feedbackMessage}
    <div
      role="status"
      class="flex items-center justify-between gap-3 rounded-[var(--ss-radius-control)] border border-[#b9e2cb] bg-[#e7f5ec] px-4 py-3 text-xs font-medium text-[#216843]"
    >
      <span>{feedbackMessage}</span>
      <Button
        size="sm"
        variant="ghost"
        aria-label="Tutup pesan"
        onclick={() => (feedbackMessage = null)}
      >
        <DashboardIcon name="close" size={14} />
      </Button>
    </div>
  {/if}

  {#if errorMessage}
    <div
      role="alert"
      class="flex items-center justify-between gap-3 rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-[#ffeded] px-4 py-3 text-xs font-medium text-[#a63737]"
    >
      <span>{errorMessage}</span>
      <Button
        size="sm"
        variant="ghost"
        aria-label="Tutup pesan galat"
        onclick={() => (errorMessage = null)}
      >
        <DashboardIcon name="close" size={14} />
      </Button>
    </div>
  {/if}

  <div class="grid grid-cols-1 gap-5 lg:grid-cols-12">
    <!-- Daftar Kasus -->
    <aside class="lg:col-span-4">
      <Card class="!p-0 overflow-hidden">
        <div
          class="flex items-center justify-between border-b border-[var(--ss-line)] px-5 py-4"
        >
          <h2 class="text-sm font-bold text-[var(--ss-coastal)]">Daftar Kasus</h2>
          <span class="text-xs text-[var(--ss-muted)] tabular-nums">
            {cases.length} Kasus
          </span>
        </div>

        {#if loadingList}
          <div class="px-5 py-8 text-center text-xs text-[var(--ss-muted)]">
            Memuat daftar Kasus...
          </div>
        {:else if cases.length === 0}
          <div class="px-5 py-8 text-center text-xs text-[var(--ss-muted)]">
            Belum ada Kasus yang perlu ditinjau.
          </div>
        {:else}
          <ul class="divide-y divide-[var(--ss-line)]">
            {#each casesWithMeta as { item, meta } (item.id)}
              <li>
                <button
                  type="button"
                  onclick={() => handleSelectCase(item.id)}
                  class="flex w-full flex-col gap-2 px-5 py-4 text-left transition-colors {item.id ===
                  selectedCaseId
                    ? 'bg-[#eaf6f3]'
                    : 'hover:bg-[var(--ss-warm)]'}"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-mono text-xs font-bold text-[var(--ss-coastal)]">
                      KAS-{item.id.slice(-4).toUpperCase()}
                    </span>
                    <Badge tone={statusTone(item.status)} glyph={caseStatusGlyph(item.status)}>
                      {meta.label}
                    </Badge>
                  </div>
                  <p class="text-xs font-semibold text-[var(--ss-coastal)]">
                    {triggerKindLabel(item.trigger_kind)}
                  </p>
                  <p class="text-[11px] text-[var(--ss-muted)] tabular-nums">
                    {item.trip_count} Trip Terdampak · {formatDateTimeId(item.created_at)}
                  </p>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </Card>
    </aside>

    <!-- Detail Kasus -->
    <div class="grid grid-cols-1 gap-5 lg:col-span-8">
      {#if loadingDetail}
        <Card class="py-12 text-center text-sm text-[var(--ss-muted)]">
          Memuat detail Kasus...
        </Card>
      {:else if !activeDetail}
        <Card class="py-12 text-center text-sm text-[var(--ss-muted)]">
          Pilih Kasus di sebelah kiri untuk melihat Opsi Trip dan Simulasi Kas.
        </Card>
      {:else}
        <!-- Ringkasan Kasus -->
        <Card>
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div>
              <div class="flex flex-wrap items-center gap-2">
                <h2 class="text-base font-bold text-[var(--ss-coastal)]">
                  KAS-{activeDetail.id.slice(-4).toUpperCase()}
                </h2>
                {#if activeMeta}
                  <Badge tone={statusTone(activeDetail.status)} glyph={caseStatusGlyph(activeDetail.status)}>
                    {activeMeta.label}
                  </Badge>
                {/if}
              </div>
              <p class="mt-1 text-xs text-[var(--ss-muted)]">
                {#if selectedSummary}
                  Pemicu: {triggerKindLabel(selectedSummary.trigger_kind)} ·
                {/if}
                {activeDetail.trips.length} Trip Terdampak
              </p>
            </div>

            {#if activeDetail.response_deadline}
              <div class="text-right text-xs">
                <p class="text-[var(--ss-muted)]">Tenggat Jawaban</p>
                <p class="font-semibold text-[var(--ss-coastal)] tabular-nums">
                  {formatDateTimeId(activeDetail.response_deadline)}
                </p>
              </div>
            {/if}
          </div>
        </Card>

        <!-- Daftar Trip Terdampak & Opsi Trip -->
        {#each activeDetail.trips as trip, i (trip.trip_id)}
          <TripOptionCard
            {trip}
            index={i}
            selectedOptionId={selectedDecisions[trip.trip_id] ?? trip.decision}
            canSelect={canOwnerSelectOptions}
            onSelectOption={handleSelectOption}
          />
        {/each}

        <!-- Panel Tindakan sesuai Peran -->
        <ApprovalActionPanel
          role={effectiveRole}
          status={activeDetail.status}
          {allTripsDecided}
          {totalTrips}
          {decidedCount}
          bind:responseDeadline={responseDeadlineInput}
          bind:messageTemplate
          savedDeadline={activeDetail.response_deadline}
          {submitting}
          onSubmitToOwner={handleSubmitToOwner}
          onApprove={handleApprove}
          onReject={handleReject}
        />

        <!-- Pratinjau Outbox jika sudah ada pesan -->
        {#if activeDetail.messages.length > 0}
          <Card>
            <h3 class="text-sm font-bold text-[var(--ss-coastal)]">
              Draf & Riwayat Pesan Outbox ({activeDetail.messages.length})
            </h3>
            <ul class="mt-3 divide-y divide-[var(--ss-line)]">
              {#each activeDetail.messages as msg (msg.id)}
                <li class="py-3 first:pt-0 last:pb-0">
                  <div class="flex items-center justify-between gap-2 text-xs">
                    <span class="font-semibold text-[var(--ss-coastal)]">
                      {msg.participant_name}
                    </span>
                    <span class="text-[var(--ss-muted)]">
                      {msg.sent_at
                        ? `Terkirim ${formatDateTimeId(msg.sent_at)}`
                        : "Belum dikirim"}
                    </span>
                  </div>
                  <p class="mt-1 text-xs leading-relaxed text-[var(--ss-muted)]">
                    {msg.body}
                  </p>
                </li>
              {/each}
            </ul>
          </Card>
        {/if}
      {/if}
    </div>
  </div>
</div>
