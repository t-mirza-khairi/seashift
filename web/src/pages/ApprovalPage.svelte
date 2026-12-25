<!--
  ApprovalPage.svelte
  Layar persetujuan Kasus untuk Owner (pilih Keputusan Trip, edit teks pesan, setujui/tolak)
  dan Admin Ops (ajukan Kasus draf ke Owner).
-->
<script lang="ts">
  import { onMount } from "svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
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
    type CaseSummary,
    type DataSource,
  } from "../lib/api/cases";

  let {
    session = null,
    initialCaseId = null,
  }: {
    session?: AuthSession | null;
    initialCaseId?: string | null;
  } = $props();

  let cases = $state<CaseSummary[]>([]);
  let selectedCaseId = $state<string | null>(null);
  let activeDetail = $state<CaseDetail | null>(null);
  let dataSource = $state<DataSource>("api");

  let loadingList = $state(true);
  let loadingDetail = $state(false);
  let submitting = $state(false);
  let errorMessage = $state<string | null>(null);
  let feedbackMessage = $state<string | null>(null);

  // Hanya dipakai saat belum masuk (mode simulasi) agar kedua peran bisa diuji di UI.
  let previewRole = $state<UserRole>("owner");
  const effectiveRole = $derived<UserRole>(session?.user.role ?? previewRole);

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

<div class="space-y-6">
  <!-- Header -->
  <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div>
      <div class="flex flex-wrap items-center gap-2">
        <h1 class="text-2xl font-bold tracking-tight text-[#0F172A]">
          Persetujuan Kasus
        </h1>
        <span
          class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium {dataSource ===
          'api'
            ? 'border-[#A7F3D0] bg-[#ECFDF5] text-[#047857]'
            : 'border-[#BAE6FD] bg-[#F0F9FF] text-[#0369A1]'}"
        >
          <span
            class="h-1.5 w-1.5 rounded-full {dataSource === 'api'
              ? 'bg-[#059669]'
              : 'bg-[#0284C7]'}"
          ></span>
          {dataSource === "api" ? "Terhubung ke API" : "Data mock (kontrak #5)"}
        </span>
      </div>
      <p class="mt-1 text-sm text-[#64748B]">
        Tinjau Opsi Trip, periksa Simulasi Kas terkunci, lalu ajukan atau sahkan Keputusan Trip.
      </p>
    </div>

    {#if session === null}
      <div
        class="inline-flex items-center gap-1 rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] p-1 text-xs"
        role="group"
        aria-label="Pratinjau peran simulasi"
      >
        <span class="px-2 font-medium text-[#64748B]">Pratinjau peran:</span>
        <button
          type="button"
          onclick={() => (previewRole = "owner")}
          class="rounded-md px-2.5 py-1 font-medium transition-colors {previewRole ===
          'owner'
            ? 'bg-white text-[#176B73] shadow-xs'
            : 'text-[#64748B] hover:text-[#0F172A]'}"
        >
          Owner
        </button>
        <button
          type="button"
          onclick={() => (previewRole = "admin_ops")}
          class="rounded-md px-2.5 py-1 font-medium transition-colors {previewRole ===
          'admin_ops'
            ? 'bg-white text-[#176B73] shadow-xs'
            : 'text-[#64748B] hover:text-[#0F172A]'}"
        >
          Admin Ops
        </button>
      </div>
    {/if}
  </div>

  {#if feedbackMessage}
    <div
      role="status"
      class="flex items-center justify-between gap-3 rounded-xl border border-[#A7F3D0] bg-[#ECFDF5] px-4 py-3 text-xs font-medium text-[#065F46]"
    >
      <span>{feedbackMessage}</span>
      <button
        type="button"
        aria-label="Tutup pesan"
        onclick={() => (feedbackMessage = null)}
        class="rounded p-1 hover:bg-white/60"
      >
        <DashboardIcon name="close" size={14} />
      </button>
    </div>
  {/if}

  {#if errorMessage}
    <div
      role="alert"
      class="flex items-center justify-between gap-3 rounded-xl border border-[#FECACA] bg-[#FEF2F2] px-4 py-3 text-xs font-medium text-[#991B1B]"
    >
      <span>{errorMessage}</span>
      <button
        type="button"
        aria-label="Tutup pesan galat"
        onclick={() => (errorMessage = null)}
        class="rounded p-1 hover:bg-white/60"
      >
        <DashboardIcon name="close" size={14} />
      </button>
    </div>
  {/if}

  <div class="grid grid-cols-1 gap-6 lg:grid-cols-12">
    <!-- Daftar Kasus -->
    <aside class="lg:col-span-4">
      <div class="rounded-xl border border-[#E5E7EB] bg-white">
        <div
          class="flex items-center justify-between border-b border-[#E5E7EB] px-4 py-3.5"
        >
          <h2 class="text-sm font-semibold text-[#0F172A]">Daftar Kasus</h2>
          <span class="text-xs text-[#64748B] tabular-nums">
            {cases.length} Kasus
          </span>
        </div>

        {#if loadingList}
          <div class="px-4 py-8 text-center text-xs text-[#64748B]">
            Memuat daftar Kasus...
          </div>
        {:else if cases.length === 0}
          <div class="px-4 py-8 text-center text-xs text-[#64748B]">
            Belum ada Kasus yang perlu ditinjau.
          </div>
        {:else}
          <ul class="divide-y divide-[#F1F5F9]">
            {#each casesWithMeta as { item, meta } (item.id)}
              <li>
                <button
                  type="button"
                  onclick={() => handleSelectCase(item.id)}
                  class="flex w-full flex-col gap-2 px-4 py-3.5 text-left transition-colors {item.id ===
                  selectedCaseId
                    ? 'bg-[#F0F7F7]'
                    : 'hover:bg-[#FAFAFA]'}"
                >
                  <div class="flex items-center justify-between gap-2">
                    <span class="font-mono text-xs font-semibold text-[#0F172A]">
                      KAS-{item.id.slice(-4).toUpperCase()}
                    </span>
                    <span
                      class="inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-[11px] font-medium {meta.badgeClass}"
                    >
                      <span class="h-1.5 w-1.5 rounded-full {meta.dotClass}"></span>
                      {meta.label}
                    </span>
                  </div>
                  <p class="text-xs font-medium text-[#334155]">
                    {triggerKindLabel(item.trigger_kind)}
                  </p>
                  <p class="text-[11px] text-[#64748B] tabular-nums">
                    {item.trip_count} Trip Terdampak · {formatDateTimeId(item.created_at)}
                  </p>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </aside>

    <!-- Detail Kasus -->
    <div class="space-y-5 lg:col-span-8">
      {#if loadingDetail}
        <div
          class="rounded-xl border border-[#E5E7EB] bg-white px-6 py-12 text-center text-sm text-[#64748B]"
        >
          Memuat detail Kasus...
        </div>
      {:else if !activeDetail}
        <div
          class="rounded-xl border border-[#E5E7EB] bg-white px-6 py-12 text-center text-sm text-[#64748B]"
        >
          Pilih Kasus di sebelah kiri untuk melihat Opsi Trip dan Simulasi Kas.
        </div>
      {:else}
        <!-- Ringkasan Kasus -->
        <section class="rounded-xl border border-[#E5E7EB] bg-white p-5">
          <div class="flex flex-wrap items-start justify-between gap-3">
            <div>
              <div class="flex flex-wrap items-center gap-2">
                <h2 class="text-base font-bold text-[#0F172A]">
                  KAS-{activeDetail.id.slice(-4).toUpperCase()}
                </h2>
                {#if activeMeta}
                  <span
                    class="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium {activeMeta.badgeClass}"
                  >
                    <span class="h-1.5 w-1.5 rounded-full {activeMeta.dotClass}"></span>
                    {activeMeta.label}
                  </span>
                {/if}
              </div>
              <p class="mt-1 text-xs text-[#64748B]">
                {#if selectedSummary}
                  Pemicu: {triggerKindLabel(selectedSummary.trigger_kind)} ·
                {/if}
                {activeDetail.trips.length} Trip Terdampak
              </p>
            </div>

            {#if activeDetail.response_deadline}
              <div class="text-right text-xs">
                <p class="text-[#64748B]">Tenggat Jawaban</p>
                <p class="font-semibold text-[#0F172A] tabular-nums">
                  {formatDateTimeId(activeDetail.response_deadline)}
                </p>
              </div>
            {/if}
          </div>
        </section>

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
          <section class="rounded-xl border border-[#E5E7EB] bg-white p-5">
            <h3 class="text-sm font-semibold text-[#0F172A]">
              Draf & Riwayat Pesan Outbox ({activeDetail.messages.length})
            </h3>
            <ul class="mt-3 divide-y divide-[#F1F5F9]">
              {#each activeDetail.messages as msg (msg.id)}
                <li class="py-3 first:pt-0 last:pb-0">
                  <div class="flex items-center justify-between gap-2 text-xs">
                    <span class="font-semibold text-[#0F172A]">
                      {msg.participant_name}
                    </span>
                    <span class="text-[#64748B]">
                      {msg.sent_at
                        ? `Terkirim ${formatDateTimeId(msg.sent_at)}`
                        : "Belum dikirim"}
                    </span>
                  </div>
                  <p class="mt-1 text-xs leading-relaxed text-[#475569]">
                    {msg.body}
                  </p>
                </li>
              {/each}
            </ul>
          </section>
        {/if}
      {/if}
    </div>
  </div>
</div>
