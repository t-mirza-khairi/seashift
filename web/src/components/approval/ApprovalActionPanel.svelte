<!--
  ApprovalActionPanel.svelte
  Panel tindakan approval sesuai peran dan aturan backend (api/src/approval.rs):
  - Owner (draft/submitted): pilih Tenggat Jawaban sebelum keberangkatan efektif, edit teks pesan
    (opsional, maks 1000 karakter), konfirmasi lewat dialog sebelum menyetujui, atau tolak dengan catatan.
  - Admin Ops (draft): hanya bisa mengajukan Kasus ke Owner.
  - Bilah aksi sticky menjaga tombol tindakan, progres Trip terpilih, dan pesan galat tetap terjangkau saat menggulir.
-->
<script lang="ts">
  import { tick } from "svelte";
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import Card from "../ui/Card.svelte";
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import type { UserRole } from "../../lib/api/auth";
  import {
    formatDateTimeId,
    formatRupiah,
    optionKindLabel,
    type CaseStatus,
    type CaseTripDetail,
  } from "../../lib/api/cases";
  import {
    approveBlockReason,
    canAdminSubmit,
    canOwnerAct,
    MAX_APPROVAL_TEXT_CHARS,
    optionTitle,
    summarizeApprovalCashOut,
    toDatetimeLocalValue,
    toIsoTimestamp,
    tripHeading,
    validateMessageTemplate,
    validateRejectNote,
    validateResponseDeadline,
  } from "../../lib/approval";

  let {
    caseId,
    role,
    status,
    trips = [],
    selectedDecisions = {},
    earliestDeparture = null,
    draftComplete,
    allTripsDecided,
    totalTrips,
    decidedCount,
    responseDeadline = $bindable(""),
    messageTemplate = $bindable(""),
    savedDeadline = null,
    submitting = false,
    actionError = null,
    onDismissError,
    onDeadlineManualEdit,
    onMessageManualEdit,
    onSubmitToOwner,
    onApprove,
    onReject,
  }: {
    caseId: string;
    role: UserRole;
    status: CaseStatus;
    trips?: CaseTripDetail[];
    selectedDecisions?: Record<string, string>;
    earliestDeparture?: string | null;
    draftComplete: boolean;
    allTripsDecided: boolean;
    totalTrips: number;
    decidedCount: number;
    responseDeadline: string;
    messageTemplate: string;
    savedDeadline?: string | null;
    submitting?: boolean;
    actionError?: string | null;
    onDismissError?: () => void;
    onDeadlineManualEdit?: () => void;
    onMessageManualEdit?: () => void;
    onSubmitToOwner: () => void;
    onApprove: () => void;
    onReject: (note: string) => void;
  } = $props();

  let rejectFormOpen = $state(false);
  let rejectNote = $state("");
  let rejectTextarea = $state<HTMLTextAreaElement>();
  let confirmDialogOpen = $state(false);
  let confirmDialog = $state<HTMLDialogElement>();

  // Tutup form penolakan & dialog konfirmasi saat berpindah Kasus atau status berubah.
  $effect(() => {
    void caseId;
    void status;
    rejectFormOpen = false;
    rejectNote = "";
    confirmDialogOpen = false;
  });

  $effect(() => {
    if (!confirmDialog) return;
    if (confirmDialogOpen && !confirmDialog.open) confirmDialog.showModal();
    if (!confirmDialogOpen && confirmDialog.open) confirmDialog.close();
  });

  const isOwner = $derived(role === "owner");
  const isOwnerActionable = $derived(canOwnerAct(role, status));
  const isAdminSubmittable = $derived(canAdminSubmit(role, status));
  const showStickyBar = $derived(isOwnerActionable || isAdminSubmittable);

  const minDeadlineValue = $derived(
    toDatetimeLocalValue(new Date(Date.now() + 60_000).toISOString()),
  );
  const maxDeadlineValue = $derived(
    earliestDeparture ? toDatetimeLocalValue(earliestDeparture) : undefined,
  );
  const deadlineError = $derived(
    validateResponseDeadline(responseDeadline, earliestDeparture),
  );
  const messageError = $derived(validateMessageTemplate(messageTemplate));
  const rejectNoteError = $derived(validateRejectNote(rejectNote));
  const messageCharCount = $derived(Array.from(messageTemplate.trim()).length);
  const rejectCharCount = $derived(Array.from(rejectNote.trim()).length);

  const blockReason = $derived(
    approveBlockReason({
      draftComplete,
      totalTrips,
      decidedCount: allTripsDecided ? totalTrips : decidedCount,
      deadlineError,
      messageError,
      submitting,
    }),
  );

  const canConfirmApprove = $derived(blockReason === null && !submitting);

  const decisionSummary = $derived(
    trips.map((trip, index) => {
      const optionId = selectedDecisions[trip.trip_id] ?? trip.decision;
      const option = trip.options.find((item) => item.id === optionId) ?? null;
      return {
        index,
        trip,
        option,
      };
    }),
  );

  const cashOutRange = $derived(summarizeApprovalCashOut(trips, selectedDecisions));

  async function toggleRejectForm() {
    rejectFormOpen = !rejectFormOpen;
    if (rejectFormOpen) {
      await tick();
      rejectTextarea?.focus();
    }
  }

  function closeRejectForm() {
    rejectFormOpen = false;
    rejectNote = "";
  }

  function handleOpenConfirmDialog() {
    if (!canConfirmApprove) return;
    confirmDialogOpen = true;
  }

  function handleConfirmApprove() {
    if (!canConfirmApprove) return;
    confirmDialogOpen = false;
    onApprove();
  }

  function handleConfirmReject() {
    if (rejectNoteError !== null || !draftComplete) return;
    onReject(rejectNote.trim());
    rejectNote = "";
    rejectFormOpen = false;
  }
</script>

<Card>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <h2 class="text-sm font-bold text-[var(--ss-coastal)]">
        {isOwner ? "Keputusan Owner & Pesan Outbox" : "Pengajuan ke Owner"}
      </h2>
      <p class="mt-0.5 text-xs text-[var(--ss-muted)]">
        {#if isOwner}
          Pilih Keputusan Trip untuk setiap Trip Terdampak, sesuaikan teks pesan bila perlu, lalu setujui atau tolak.
        {:else}
          Admin Ops hanya dapat mengajukan Kasus berstatus draf ke Owner. Persetujuan dan penolakan dilakukan oleh Owner.
        {/if}
      </p>
    </div>

    <Badge tone={isOwner ? "info" : "neutral"}>
      Peran aktif: {isOwner ? "Owner" : "Admin Ops"}
    </Badge>
  </div>

  {#if (isOwnerActionable || isAdminSubmittable) && !draftComplete}
    <div
      role="status"
      class="mt-4 rounded-[var(--ss-radius-control)] border border-[#f5dfa6] bg-[#fffbeb] p-4 text-xs text-[#92400e]"
    >
      <p class="font-semibold">Draf Opsi Trip belum lengkap</p>
      <p class="mt-1">
        Setiap Trip Terdampak wajib memiliki minimal satu Opsi Trip sebelum Kasus dapat diajukan, disetujui, atau ditolak.
      </p>
    </div>
  {:else if isOwnerActionable}
    <div class="mt-5 grid grid-cols-1 gap-4 lg:grid-cols-2">
      <div>
        <label
          for="response-deadline"
          class="block text-xs font-semibold text-[var(--ss-coastal)]"
        >
          Tenggat Jawaban Peserta
        </label>
        <input
          id="response-deadline"
          type="datetime-local"
          min={minDeadlineValue}
          max={maxDeadlineValue}
          bind:value={responseDeadline}
          oninput={() => onDeadlineManualEdit?.()}
          disabled={submitting}
          aria-invalid={deadlineError !== null}
          class="mt-1.5 h-10 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none disabled:bg-[var(--ss-warm)]"
        />
        {#if deadlineError}
          <p class="mt-1 text-[11px] font-medium text-[#a63737]">
            {deadlineError}
          </p>
        {:else if earliestDeparture}
          <p class="mt-1 text-[11px] text-[var(--ss-muted)]">
            Harus lebih awal dari keberangkatan efektif paling dekat ({formatDateTimeId(earliestDeparture)}). Setelah tenggat lewat, Pilihan Bawaan berlaku otomatis.
          </p>
        {:else}
          <p class="mt-1 text-[11px] text-[var(--ss-muted)]">
            Setelah tenggat lewat, Pilihan Bawaan dalam Kebijakan Pembatalan berlaku otomatis.
          </p>
        {/if}
      </div>

      <div
        class="rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-3.5 text-xs text-[var(--ss-muted)]"
      >
        <p class="font-semibold text-[var(--ss-coastal)]">Kelengkapan Keputusan Trip</p>
        <p class="mt-1 tabular-nums">
          Terpilih: <strong class="text-[var(--ss-coastal)]">{decidedCount}</strong> dari {totalTrips} Trip Terdampak.
        </p>
        <p class="mt-1 text-[11px] text-[var(--ss-muted)]">
          Nominal refund dan voucher dihitung otomatis dari Kebijakan Pembatalan dan terkunci setelah disetujui.
        </p>
      </div>
    </div>

    <div class="mt-4">
      <div class="flex items-center justify-between gap-2">
        <label
          for="message-template"
          class="block text-xs font-semibold text-[var(--ss-coastal)]"
        >
          Teks pesan Outbox untuk Peserta (opsional)
        </label>
        <span
          class="text-[11px] tabular-nums {messageError ? 'font-semibold text-[#a63737]' : 'text-[var(--ss-muted)]'}"
        >
          {messageCharCount}/{MAX_APPROVAL_TEXT_CHARS}
        </span>
      </div>
      <textarea
        id="message-template"
        rows="4"
        maxlength={MAX_APPROVAL_TEXT_CHARS}
        bind:value={messageTemplate}
        oninput={() => onMessageManualEdit?.()}
        disabled={submitting}
        placeholder="Halo {'{nama}'}, ..."
        class="mt-1.5 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3.5 py-2.5 text-sm text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/60 focus:border-[var(--ss-ocean)] focus:outline-none disabled:bg-[var(--ss-warm)]"
      ></textarea>
      {#if messageError}
        <p class="mt-1 text-[11px] font-medium text-[#a63737]">{messageError}</p>
      {:else}
        <p class="mt-1 text-[11px] text-[var(--ss-muted)]">
          Gunakan <code class="rounded bg-[var(--ss-warm)] px-1 py-0.5 text-[var(--ss-coastal)]">{"{nama}"}</code> untuk menyisipkan nama depan Peserta. Kosongkan bila ingin memakai teks bawaan sistem.
        </p>
      {/if}
    </div>
  {:else if isAdminSubmittable}
    <div
      class="mt-4 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-4 text-xs text-[var(--ss-muted)]"
    >
      <p class="font-semibold text-[var(--ss-coastal)]">Kasus siap diajukan ke Owner</p>
      <p class="mt-0.5">
        Setelah diajukan, Owner akan memilih Keputusan Trip dan mengesahkan pesan Outbox.
      </p>
    </div>
  {:else}
    <div
      class="mt-4 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-4 text-xs text-[var(--ss-muted)]"
    >
      {#if !isOwner && status === "submitted"}
        <p class="font-semibold text-[var(--ss-coastal)]">Menunggu keputusan Owner</p>
        <p class="mt-1">
          Kasus sudah diajukan. Hanya Owner yang dapat menyetujui atau menolak Kasus ini.
        </p>
      {:else if status === "awaiting_responses" || status === "approved"}
        <p class="font-semibold text-[var(--ss-coastal)]">Kasus telah disetujui Owner</p>
        <p class="mt-1">
          Keputusan Trip dan nominal sudah terkunci. Tenggat Jawaban: {formatDateTimeId(savedDeadline)}.
        </p>
      {:else if status === "needs_manual_handling"}
        <p class="font-semibold text-[#a63737]">Kasus masuk Perlu Penanganan Manual</p>
        <p class="mt-1">
          Agen tidak lagi memproses Kasus ini secara otomatis. Silakan koordinasikan penjadwalan ulang secara manual.
        </p>
      {:else if status === "rejected"}
        <p class="font-semibold text-[#a63737]">Kasus ditolak Owner</p>
        <p class="mt-1">
          Menunggu agen menyusun ulang Opsi Trip berdasarkan catatan penolakan.
        </p>
      {:else}
        <p class="font-semibold text-[var(--ss-coastal)]">Kasus selesai</p>
        <p class="mt-1">Seluruh tindak lanjut Kasus ini sudah selesai.</p>
      {/if}
    </div>
  {/if}
</Card>

{#if showStickyBar}
  <section
    aria-label="Bilah aksi persetujuan Kasus"
    class="sticky-action-bar rounded-[18px] border border-[var(--ss-line)] bg-white/95 p-3.5 backdrop-blur-sm sm:px-5 sm:py-4"
  >
    {#if actionError}
      <div
        role="alert"
        class="mb-3 flex items-start justify-between gap-3 rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-[#ffeded] px-3.5 py-2.5 text-xs font-medium text-[#a63737]"
      >
        <span>{actionError}</span>
        {#if onDismissError}
          <Button
            size="sm"
            variant="ghost"
            aria-label="Tutup pesan galat"
            onclick={onDismissError}
          >
            <DashboardIcon name="close" size={14} />
          </Button>
        {/if}
      </div>
    {/if}

    {#if isOwnerActionable && draftComplete && rejectFormOpen}
      <div class="mb-3 rounded-[14px] border border-[#f5c2c2] bg-[#ffeded]/70 p-3.5">
        <div class="flex items-center justify-between gap-2">
          <label
            for="reject-note"
            class="block text-xs font-semibold text-[#a63737]"
          >
            Catatan penolakan (wajib diisi)
          </label>
          <span class="text-[11px] tabular-nums text-[#a63737]">
            {rejectCharCount}/{MAX_APPROVAL_TEXT_CHARS}
          </span>
        </div>
        <p class="mt-0.5 text-[11px] text-[#a63737]">
          Penolakan pertama meminta agen menyusun ulang opsi. Penolakan kedua memindahkan Kasus ke Perlu Penanganan Manual.
        </p>
        <textarea
          bind:this={rejectTextarea}
          id="reject-note"
          rows="2"
          maxlength={MAX_APPROVAL_TEXT_CHARS}
          bind:value={rejectNote}
          disabled={submitting}
          placeholder="Contoh: Kapal pengganti sedang perawatan, mohon cari jadwal tunda akhir pekan."
          class="mt-2 w-full rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/60 focus:border-[var(--ss-danger)] focus:outline-none"
        ></textarea>
        <div class="mt-2.5 flex flex-wrap items-center justify-end gap-2">
          <Button
            size="sm"
            variant="secondary"
            disabled={submitting}
            onclick={closeRejectForm}
          >
            Batal
          </Button>
          <Button
            size="sm"
            variant="danger"
            loading={submitting}
            disabled={rejectNoteError !== null}
            onclick={handleConfirmReject}
          >
            {submitting ? "Mengirim..." : "Konfirmasi Penolakan"}
          </Button>
        </div>
      </div>
    {/if}

    <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
      <div class="min-w-0">
        {#if isOwnerActionable}
          <div class="flex flex-wrap items-center gap-2">
            <span
              class="inline-flex items-center rounded-full px-2.5 py-0.5 text-xs font-semibold tabular-nums {allTripsDecided
                ? 'bg-[#e7f5ec] text-[#216843]'
                : 'bg-[#fff4de] text-[#92400e]'}"
            >
              {decidedCount}/{totalTrips} Trip dipilih
            </span>
            {#if !blockReason}
              <span class="text-xs text-[var(--ss-muted)]">
                Siap dikonfirmasi sebelum dikunci.
              </span>
            {/if}
          </div>
          {#if blockReason}
            <p role="status" class="mt-1 text-xs font-medium text-[#92400e]">
              {blockReason}
            </p>
          {/if}
        {:else}
          <div class="flex flex-wrap items-center gap-2">
            <span class="inline-flex items-center rounded-full bg-[#eef7f5] px-2.5 py-0.5 text-xs font-semibold tabular-nums text-[var(--ss-ocean)]">
              {totalTrips} Trip Terdampak
            </span>
            <span class="text-xs text-[var(--ss-muted)]">
              {draftComplete
                ? "Draf lengkap dan siap diajukan ke Owner."
                : "Draf Opsi Trip belum lengkap."}
            </span>
          </div>
        {/if}
      </div>

      <div class="flex flex-wrap items-center justify-end gap-2">
        {#if isOwnerActionable}
          <Button
            variant="secondary"
            aria-expanded={rejectFormOpen}
            disabled={submitting || !draftComplete}
            onclick={toggleRejectForm}
          >
            {rejectFormOpen ? "Tutup Penolakan" : "Tolak Kasus"}
          </Button>

          <Button
            variant={rejectFormOpen ? "ghost" : "primary"}
            loading={submitting}
            disabled={!canConfirmApprove}
            onclick={handleOpenConfirmDialog}
          >
            <DashboardIcon name="check" size={16} />
            <span>{submitting ? "Menyimpan..." : "Setujui Kasus"}</span>
          </Button>
        {:else if isAdminSubmittable}
          <Button
            loading={submitting}
            disabled={!draftComplete}
            onclick={onSubmitToOwner}
          >
            <DashboardIcon name="approval" size={16} />
            <span>{submitting ? "Mengajukan..." : "Ajukan ke Owner"}</span>
          </Button>
        {/if}
      </div>
    </div>
  </section>
{/if}

<dialog
  bind:this={confirmDialog}
  aria-labelledby="confirm-approve-dialog-title"
  aria-describedby="confirm-approve-dialog-desc"
  closedby={submitting ? "none" : "any"}
  onclose={() => {
    if (!submitting) confirmDialogOpen = false;
  }}
  class="confirm-approve-dialog"
>
  <div class="flex flex-col">
    <header class="flex items-start justify-between gap-3 border-b border-[var(--ss-line)] px-5 py-4">
      <div>
        <p class="text-[11px] font-bold tracking-wider uppercase text-[var(--ss-ocean)]">
          Konfirmasi persetujuan
        </p>
        <h2
          id="confirm-approve-dialog-title"
          class="mt-0.5 text-base font-bold text-[var(--ss-coastal)]"
        >
          Setujui & Kunci Keputusan Kasus?
        </h2>
      </div>
      <button
        type="button"
        aria-label="Tutup dialog konfirmasi"
        disabled={submitting}
        onclick={() => (confirmDialogOpen = false)}
        class="inline-flex h-8 w-8 items-center justify-center rounded-lg bg-[#f2f6f7] text-[var(--ss-muted)] hover:bg-[var(--ss-mint)] disabled:opacity-50"
      >
        <DashboardIcon name="close" size={16} />
      </button>
    </header>

    <div class="space-y-4 px-5 py-4 text-xs text-[var(--ss-coastal)]">
      <p id="confirm-approve-dialog-desc" class="text-[var(--ss-muted)]">
        Setelah disetujui, Keputusan Trip dan nominal Simulasi Kas terkunci serta Tautan Opsi dibuat untuk semua Peserta.
      </p>

      <div class="space-y-2">
        <p class="font-semibold text-[var(--ss-coastal)]">Ringkasan Keputusan Trip</p>
        <ul class="space-y-2">
          {#each decisionSummary as item (item.trip.trip_id)}
            <li class="rounded-xl border border-[var(--ss-line)] bg-[var(--ss-warm)] p-3">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="font-semibold text-[var(--ss-coastal)]">
                  {tripHeading(item.trip, item.index)}
                </span>
                {#if item.option}
                  <Badge tone={item.option.kind === "cancel" ? "danger" : "info"}>
                    {optionKindLabel(item.option.kind)}
                  </Badge>
                {/if}
              </div>
              {#if item.option}
                <p class="mt-1 font-medium text-[var(--ss-coastal)]">
                  {optionTitle(item.trip, item.option)}
                </p>
                {#if item.option.summary.trim()}
                  <p class="mt-0.5 text-[11px] text-[var(--ss-muted)]">{item.option.summary}</p>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      </div>

      <div class="grid grid-cols-1 gap-3 rounded-xl border border-[var(--ss-line)] bg-white p-3.5 sm:grid-cols-2">
        <div>
          <p class="text-[11px] text-[var(--ss-muted)]">Tenggat Jawaban</p>
          <p class="mt-0.5 font-semibold text-[var(--ss-coastal)] tabular-nums">
            {formatDateTimeId(toIsoTimestamp(responseDeadline))}
          </p>
        </div>
        <div>
          <p class="text-[11px] text-[var(--ss-muted)]">Rentang kas keluar</p>
          <p class="mt-0.5 font-semibold text-[var(--ss-coastal)] tabular-nums">
            {#if cashOutRange.minOut === cashOutRange.maxOut}
              {formatRupiah(cashOutRange.minOut)}
            {:else}
              {formatRupiah(cashOutRange.minOut)} – {formatRupiah(cashOutRange.maxOut)}
            {/if}
          </p>
          <p class="mt-0.5 text-[11px] text-[var(--ss-muted)] tabular-nums">
            Perkiraan campuran: {formatRupiah(cashOutRange.mixedOut)}
          </p>
        </div>
      </div>
    </div>

    <footer class="flex items-center justify-end gap-2.5 border-t border-[var(--ss-line)] px-5 py-3.5">
      <Button
        variant="secondary"
        disabled={submitting}
        onclick={() => (confirmDialogOpen = false)}
      >
        Batal
      </Button>
      <Button
        loading={submitting}
        disabled={!canConfirmApprove}
        onclick={handleConfirmApprove}
      >
        <DashboardIcon name="check" size={16} />
        <span>Ya, Setujui & Kunci</span>
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .sticky-action-bar {
    position: sticky;
    bottom: 12px;
    z-index: 15;
    max-height: 75dvh;
    overflow-y: auto;
    box-shadow: 0 12px 28px -10px #123b4a33, 0 2px 6px #123b4a12;
  }

  @media (max-width: 760px) {
    .sticky-action-bar {
      bottom: calc(74px + env(safe-area-inset-bottom));
    }
  }

  .confirm-approve-dialog {
    margin: auto;
    width: min(560px, calc(100vw - 24px));
    max-height: calc(100vh - 32px);
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 24px 64px #123b4a42;
    overflow: auto;
  }

  .confirm-approve-dialog::backdrop {
    background: #123b4a7a;
    backdrop-filter: blur(2px);
  }

  :global(body:has(dialog.confirm-approve-dialog[open])) {
    overflow: hidden;
  }
</style>
