<!--
  ApprovalPage.svelte
  Layar persetujuan Kasus (issue #31) yang diselaraskan dengan Approval Gate backend (issue #24):
  - Owner: memilih Keputusan Trip per Trip, mengedit teks pesan Outbox, mengatur Tenggat Jawaban,
    menyetujui langsung dari draf/diajukan, atau menolak dengan catatan.
  - Admin Ops: hanya dapat mengajukan Kasus berstatus draf ke Owner.
  - Nominal Simulasi Kas tampil read-only dan tidak pernah dikirim dalam request approve.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import Card from "../components/ui/Card.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import Button from "../components/ui/Button.svelte";
  import TripOptionCard from "../components/approval/TripOptionCard.svelte";
  import ApprovalActionPanel from "../components/approval/ApprovalActionPanel.svelte";
  import type { AuthSession, UserRole } from "../lib/api/auth";
  import { ApiError } from "../lib/api/client";
  import {
    caseCode,
    caseStatusGlyph,
    caseStatusLabel,
    caseStatusTone,
    triggerKindLabel,
  } from "../lib/caseLabels";
  import {
    approvalSubtitle,
    buildApproveBody,
    canOwnerAct,
    defaultMessageTemplate,
    defaultResponseDeadline,
    earliestEffectiveDeparture,
    hasCompleteDraft,
    initialSelectedDecisions,
    validateMessageTemplate,
    validateRejectNote,
    validateResponseDeadline,
  } from "../lib/approval";
  import {
    approveCase,
    DEFAULT_MESSAGE_TEMPLATE,
    formatDateTimeId,
    getCaseDetail,
    listCases,
    rejectCase,
    simulateMockApprove,
    simulateMockReject,
    simulateMockSubmit,
    submitCase,
    type CaseDetail,
    type CaseSummary,
    type DataSource,
  } from "../lib/api/cases";

  let {
    session = null,
    role,
    initialCaseId = null,
    onChanged,
  }: {
    session?: AuthSession | null;
    role?: UserRole;
    initialCaseId?: string | null;
    onChanged?: () => void;
  } = $props();

  let cases = $state<CaseSummary[]>([]);
  let selectedCaseId = $state<string | null>(null);
  let activeDetail = $state<CaseDetail | null>(null);
  let dataSource = $state<DataSource>("api");

  let loadingList = $state(true);
  let loadingDetail = $state(false);
  let submitting = $state(false);
  let loadError = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let feedbackMessage = $state<string | null>(null);

  const effectiveRole = $derived<UserRole>(session?.user.role ?? role ?? "admin_ops");

  let selectedDecisions = $state<Record<string, string>>({});
  let responseDeadlineInput = $state("");
  let deadlineEdited = $state(false);
  let messageTemplate = $state(DEFAULT_MESSAGE_TEMPLATE);
  let messageEdited = $state(false);

  const selectedSummary = $derived(
    cases.find((item) => item.id === selectedCaseId) ?? null,
  );

  const draftComplete = $derived(hasCompleteDraft(activeDetail));
  const totalTrips = $derived(activeDetail?.trips.length ?? 0);
  const decidedCount = $derived.by(() => {
    if (!activeDetail) return 0;
    return activeDetail.trips.filter((trip) =>
      Boolean(selectedDecisions[trip.trip_id]),
    ).length;
  });
  const allTripsDecided = $derived(
    draftComplete && totalTrips > 0 && decidedCount === totalTrips,
  );

  const canOwnerSelectOptions = $derived(
    activeDetail !== null &&
      draftComplete &&
      canOwnerAct(effectiveRole, activeDetail.status),
  );

  const earliestDeparture = $derived(
    activeDetail
      ? earliestEffectiveDeparture(activeDetail.trips, selectedDecisions)
      : null,
  );

  function hydrateFormFromDetail(detail: CaseDetail) {
    const nextDecisions = initialSelectedDecisions(detail);
    selectedDecisions = nextDecisions;
    deadlineEdited = false;
    responseDeadlineInput = defaultResponseDeadline(
      detail.trips,
      nextDecisions,
      detail.response_deadline,
    );
    const savedMessage = detail.messages[0]?.body;
    messageEdited = Boolean(savedMessage);
    messageTemplate = savedMessage ?? defaultMessageTemplate(detail.trips, nextDecisions);
  }

  async function loadCaseDetailById(id: string) {
    loadingDetail = true;
    loadError = null;
    actionError = null;
    try {
      const result = await getCaseDetail(id);
      activeDetail = result.data;
      dataSource = result.source;
      hydrateFormFromDetail(result.data);
    } catch (error) {
      activeDetail = null;
      loadError =
        error instanceof ApiError
          ? error.message
          : "Gagal memuat detail Kasus.";
    } finally {
      loadingDetail = false;
    }
  }

  async function loadCasesList(preferredId?: string | null) {
    loadingList = true;
    loadError = null;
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
      loadError =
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
    loadError = null;
    actionError = null;
    void loadCaseDetailById(id);
  }

  function handleSelectOption(tripId: string, optionId: string) {
    actionError = null;
    const nextDecisions = {
      ...selectedDecisions,
      [tripId]: optionId,
    };
    selectedDecisions = nextDecisions;
    if (!deadlineEdited && activeDetail) {
      responseDeadlineInput = defaultResponseDeadline(
        activeDetail.trips,
        nextDecisions,
        activeDetail.response_deadline,
      );
    }
    if (!messageEdited && activeDetail) {
      messageTemplate = defaultMessageTemplate(activeDetail.trips, nextDecisions);
    }
  }

  async function handleSubmitToOwner() {
    if (!activeDetail || !draftComplete) return;
    submitting = true;
    actionError = null;
    feedbackMessage = null;
    try {
      const res =
        dataSource === "api"
          ? await submitCase(activeDetail.id)
          : simulateMockSubmit(activeDetail.id);
      dataSource = res.source;
      feedbackMessage = "Kasus berhasil diajukan ke Owner.";
      onChanged?.();
      await loadCasesList(activeDetail.id);
    } catch (error) {
      actionError =
        error instanceof ApiError
          ? error.message
          : "Gagal mengajukan Kasus ke Owner.";
    } finally {
      submitting = false;
    }
  }

  async function handleApprove() {
    if (!activeDetail || !allTripsDecided) return;
    const deadlineError = validateResponseDeadline(
      responseDeadlineInput,
      earliestDeparture,
    );
    if (deadlineError) {
      actionError = deadlineError;
      return;
    }
    const templateError = validateMessageTemplate(messageTemplate);
    if (templateError) {
      actionError = templateError;
      return;
    }

    submitting = true;
    actionError = null;
    feedbackMessage = null;
    try {
      const payload = buildApproveBody(
        activeDetail.trips,
        selectedDecisions,
        responseDeadlineInput,
        messageTemplate,
      );
      const res =
        dataSource === "api"
          ? await approveCase(activeDetail.id, payload)
          : simulateMockApprove(activeDetail.id, payload);
      dataSource = res.source;
      feedbackMessage =
        "Kasus disetujui. Keputusan Trip dan nominal terkunci, pesan siap dikirim di Outbox.";
      onChanged?.();
      await loadCasesList(activeDetail.id);
    } catch (error) {
      actionError =
        error instanceof ApiError
          ? error.message
          : "Gagal menyetujui Kasus.";
    } finally {
      submitting = false;
    }
  }

  async function handleReject(note: string) {
    if (!activeDetail || !draftComplete) return;
    const noteError = validateRejectNote(note);
    if (noteError) {
      actionError = noteError;
      return;
    }

    submitting = true;
    actionError = null;
    feedbackMessage = null;
    try {
      const res =
        dataSource === "api"
          ? await rejectCase(activeDetail.id, { note })
          : simulateMockReject(activeDetail.id, { note });
      dataSource = res.source;
      feedbackMessage =
        res.data.status === "needs_manual_handling"
          ? "Kasus ditolak kedua kalinya dan dipindahkan ke Perlu Penanganan Manual."
          : "Kasus ditolak dengan catatan. Agen dapat menyusun ulang Opsi Trip.";
      onChanged?.();
      await loadCasesList(activeDetail.id);
    } catch (error) {
      actionError =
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
  <!-- Ringkasan peran -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <p class="text-sm text-[var(--ss-muted)]">
      {approvalSubtitle(effectiveRole)}
    </p>
    {#if dataSource === "mock"}
      <Badge tone="info">Data simulasi</Badge>
    {/if}
  </div>

  {#if dataSource === "mock" && !loadingList}
    <div
      role="status"
      class="rounded-[var(--ss-radius-control)] border border-[#cfe5ec] bg-[#eff8fb] px-4 py-3 text-xs text-[var(--ss-coastal)]"
    >
      Menampilkan data contoh karena daftar Kasus belum tersedia.
    </div>
  {/if}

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

  {#if loadError}
    <div
      role="alert"
      class="flex items-center justify-between gap-3 rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-[#ffeded] px-4 py-3 text-xs font-medium text-[#a63737]"
    >
      <span>{loadError}</span>
      <Button
        size="sm"
        variant="ghost"
        aria-label="Tutup pesan galat"
        onclick={() => (loadError = null)}
      >
        <DashboardIcon name="close" size={14} />
      </Button>
    </div>
  {/if}

  <div class="grid grid-cols-1 gap-5 lg:grid-cols-12 lg:items-start">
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
            {#each cases as item (item.id)}
              <li>
                <button
                  type="button"
                  aria-current={item.id === selectedCaseId ? "true" : undefined}
                  onclick={() => handleSelectCase(item.id)}
                  class="flex w-full flex-col gap-2 px-5 py-4 text-left transition-colors {item.id ===
                  selectedCaseId
                    ? 'bg-[#eaf6f3] shadow-[inset_3px_0_0_0_var(--ss-ocean)]'
                    : 'hover:bg-[var(--ss-warm)]'}"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-mono text-xs font-bold text-[var(--ss-coastal)]">
                      {caseCode(item.id)}
                    </span>
                    <Badge
                      tone={caseStatusTone(item.status)}
                      glyph={caseStatusGlyph(item.status)}
                    >
                      {caseStatusLabel(item.status)}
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
    <div class="grid grid-cols-1 content-start gap-5 lg:col-span-8">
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
                  {caseCode(activeDetail.id)}
                </h2>
                <Badge
                  tone={caseStatusTone(activeDetail.status)}
                  glyph={caseStatusGlyph(activeDetail.status)}
                >
                  {caseStatusLabel(activeDetail.status)}
                </Badge>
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
          caseId={activeDetail.id}
          role={effectiveRole}
          status={activeDetail.status}
          trips={activeDetail.trips}
          {selectedDecisions}
          {earliestDeparture}
          {draftComplete}
          {allTripsDecided}
          {totalTrips}
          {decidedCount}
          bind:responseDeadline={responseDeadlineInput}
          bind:messageTemplate
          savedDeadline={activeDetail.response_deadline}
          {submitting}
          {actionError}
          onDismissError={() => (actionError = null)}
          onDeadlineManualEdit={() => {
            deadlineEdited = true;
            actionError = null;
          }}
          onMessageManualEdit={() => {
            messageEdited = true;
            actionError = null;
          }}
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
