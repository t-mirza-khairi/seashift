<!--
  ApprovalActionPanel.svelte
  Panel tindakan approval sesuai peran dan aturan backend (api/src/approval.rs):
  - Owner (draft/submitted): pilih Tenggat Jawaban masa depan, edit teks pesan (opsional, maks 1000 karakter),
    setujui, atau tolak dengan catatan (wajib 1–1000 karakter).
  - Admin Ops (draft): hanya bisa mengajukan Kasus ke Owner.
  - Kasus yang belum punya Opsi Trip untuk semua Trip tidak bisa diajukan/disetujui/ditolak.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import Card from "../ui/Card.svelte";
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import type { UserRole } from "../../lib/api/auth";
  import { formatDateTimeId, type CaseStatus } from "../../lib/api/cases";
  import {
    canAdminSubmit,
    canOwnerAct,
    isFutureDeadline,
    MAX_APPROVAL_TEXT_CHARS,
    toDatetimeLocalValue,
    validateMessageTemplate,
    validateRejectNote,
  } from "../../lib/approval";

  let {
    caseId,
    role,
    status,
    draftComplete,
    allTripsDecided,
    totalTrips,
    decidedCount,
    responseDeadline = $bindable(""),
    messageTemplate = $bindable(""),
    savedDeadline = null,
    submitting = false,
    onSubmitToOwner,
    onApprove,
    onReject,
  }: {
    caseId: string;
    role: UserRole;
    status: CaseStatus;
    draftComplete: boolean;
    allTripsDecided: boolean;
    totalTrips: number;
    decidedCount: number;
    responseDeadline: string;
    messageTemplate: string;
    savedDeadline?: string | null;
    submitting?: boolean;
    onSubmitToOwner: () => void;
    onApprove: () => void;
    onReject: (note: string) => void;
  } = $props();

  let rejectFormOpen = $state(false);
  let rejectNote = $state("");

  // Tutup form penolakan saat berpindah Kasus atau status berubah.
  $effect(() => {
    void caseId;
    void status;
    rejectFormOpen = false;
    rejectNote = "";
  });

  const isOwner = $derived(role === "owner");
  const isOwnerActionable = $derived(canOwnerAct(role, status));
  const isAdminSubmittable = $derived(canAdminSubmit(role, status));

  const minDeadlineValue = $derived(
    toDatetimeLocalValue(new Date(Date.now() + 60_000).toISOString()),
  );
  const deadlineValid = $derived(isFutureDeadline(responseDeadline));
  const messageError = $derived(validateMessageTemplate(messageTemplate));
  const rejectNoteError = $derived(validateRejectNote(rejectNote));
  const messageCharCount = $derived(Array.from(messageTemplate.trim()).length);
  const rejectCharCount = $derived(Array.from(rejectNote.trim()).length);

  const canConfirmApprove = $derived(
    draftComplete &&
      allTripsDecided &&
      deadlineValid &&
      messageError === null &&
      !submitting,
  );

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
          bind:value={responseDeadline}
          disabled={submitting}
          aria-invalid={responseDeadline !== "" && !deadlineValid}
          class="mt-1.5 h-10 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none disabled:bg-[var(--ss-warm)]"
        />
        {#if responseDeadline && !deadlineValid}
          <p class="mt-1 text-[11px] font-medium text-[#a63737]">
            Tenggat Jawaban harus di masa depan.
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
          Nominal refund dan voucher dihitung dari Kebijakan Pembatalan di server dan tidak dikirim dari formulir ini.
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

    <div
      class="mt-5 flex flex-wrap items-center justify-end gap-2.5 border-t border-[var(--ss-line)] pt-4"
    >
      <Button
        variant="secondary"
        disabled={submitting}
        onclick={() => (rejectFormOpen = !rejectFormOpen)}
      >
        Tolak Kasus
      </Button>

      <Button
        loading={submitting}
        disabled={!canConfirmApprove}
        onclick={onApprove}
      >
        <DashboardIcon name="check" size={16} />
        <span>{submitting ? "Menyimpan..." : "Setujui Kasus"}</span>
      </Button>
    </div>

    {#if rejectFormOpen}
      <div class="mt-4 rounded-[16px] border border-[#f5c2c2] bg-[#ffeded]/70 p-4">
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
          id="reject-note"
          rows="3"
          maxlength={MAX_APPROVAL_TEXT_CHARS}
          bind:value={rejectNote}
          disabled={submitting}
          placeholder="Contoh: Kapal pengganti sedang perawatan, mohon cari jadwal tunda akhir pekan."
          class="mt-2 w-full rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/60 focus:border-[var(--ss-danger)] focus:outline-none"
        ></textarea>
        <div class="mt-3 flex items-center justify-end gap-2">
          <Button
            size="sm"
            variant="secondary"
            disabled={submitting}
            onclick={() => {
              rejectFormOpen = false;
              rejectNote = "";
            }}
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
  {:else if isAdminSubmittable}
    <div
      class="mt-4 flex flex-col gap-3 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-4 sm:flex-row sm:items-center sm:justify-between"
    >
      <div class="text-xs text-[var(--ss-muted)]">
        <p class="font-semibold text-[var(--ss-coastal)]">Kasus siap diajukan ke Owner</p>
        <p class="mt-0.5">
          Setelah diajukan, Owner akan memilih Keputusan Trip dan mengesahkan pesan Outbox.
        </p>
      </div>
      <Button loading={submitting} disabled={!draftComplete} onclick={onSubmitToOwner}>
        <DashboardIcon name="approval" size={16} />
        <span>{submitting ? "Mengajukan..." : "Ajukan ke Owner"}</span>
      </Button>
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
