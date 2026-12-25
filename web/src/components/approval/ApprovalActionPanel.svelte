<!--
  ApprovalActionPanel.svelte
  Panel tindakan approval sesuai peran:
  - Owner: atur Tenggat Jawaban, edit teks pesan Outbox, setujui atau tolak dengan catatan.
  - Admin Ops: hanya bisa mengajukan draf Kasus ke Owner.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import type { UserRole } from "../../lib/api/auth";
  import { formatDateTimeId, type CaseStatus } from "../../lib/api/cases";

  let {
    role,
    status,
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
    role: UserRole;
    status: CaseStatus;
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

  const isOwner = $derived(role === "owner");
  const isOwnerActionable = $derived(
    isOwner && (status === "draft" || status === "submitted"),
  );
  const isAdminSubmittable = $derived(!isOwner && status === "draft");

  function handleConfirmReject() {
    const trimmed = rejectNote.trim();
    if (!trimmed) return;
    onReject(trimmed);
    rejectNote = "";
    rejectFormOpen = false;
  }
</script>

<section
  aria-label="Tindakan Kasus"
  class="rounded-xl border border-[#E5E7EB] bg-white p-5"
>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div>
      <h2 class="text-sm font-semibold text-[#0F172A]">
        {isOwner ? "Keputusan Owner & Pesan Outbox" : "Pengajuan ke Owner"}
      </h2>
      <p class="mt-0.5 text-xs text-[#64748B]">
        {#if isOwner}
          Pilih Keputusan Trip untuk setiap Trip Terdampak, sesuaikan teks pesan, lalu setujui atau tolak.
        {:else}
          Admin Ops hanya dapat mengajukan Kasus ke Owner. Persetujuan dan penolakan dilakukan oleh Owner.
        {/if}
      </p>
    </div>

    <span
      class="inline-flex items-center rounded-md border border-[#E2E8F0] bg-[#F8FAFC] px-2.5 py-1 text-xs font-medium text-[#334155]"
    >
      Peran aktif: {isOwner ? "Owner" : "Admin Ops"}
    </span>
  </div>

  {#if isOwnerActionable}
    <div class="mt-5 grid grid-cols-1 gap-4 lg:grid-cols-2">
      <div>
        <label
          for="response-deadline"
          class="block text-xs font-semibold text-[#334155]"
        >
          Tenggat Jawaban Peserta
        </label>
        <input
          id="response-deadline"
          type="datetime-local"
          bind:value={responseDeadline}
          disabled={submitting}
          class="mt-1.5 h-10 w-full rounded-lg border border-[#E5E7EB] bg-white px-3 text-sm text-[#0F172A] focus:border-[#176B73] focus:outline-none disabled:bg-[#F8FAFC]"
        />
        <p class="mt-1 text-[11px] text-[#64748B]">
          Setelah tenggat lewat, Pilihan Bawaan dalam Kebijakan Pembatalan berlaku otomatis.
        </p>
      </div>

      <div class="rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] p-3.5 text-xs text-[#475569]">
        <p class="font-semibold text-[#0F172A]">Kelengkapan Keputusan Trip</p>
        <p class="mt-1 tabular-nums">
          Terpilih: <strong class="text-[#0F172A]">{decidedCount}</strong> dari {totalTrips} Trip Terdampak.
        </p>
        <p class="mt-1 text-[11px] text-[#64748B]">
          Nominal refund dan voucher dihitung dari Kebijakan Pembatalan dan tidak dikirim dari formulir ini.
        </p>
      </div>
    </div>

    <div class="mt-4">
      <label
        for="message-template"
        class="block text-xs font-semibold text-[#334155]"
      >
        Teks pesan Outbox untuk Peserta
      </label>
      <textarea
        id="message-template"
        rows="4"
        bind:value={messageTemplate}
        disabled={submitting}
        placeholder="Halo {'{nama}'}, ..."
        class="mt-1.5 w-full rounded-lg border border-[#E5E7EB] bg-white px-3.5 py-2.5 text-sm text-[#0F172A] placeholder:text-[#94A3B8] focus:border-[#176B73] focus:outline-none disabled:bg-[#F8FAFC]"
      ></textarea>
      <p class="mt-1 text-[11px] text-[#64748B]">
        Gunakan <code class="rounded bg-[#F1F5F9] px-1 py-0.5 text-[#0F172A]">{"{nama}"}</code> untuk menyisipkan nama depan Peserta.
      </p>
    </div>

    <div class="mt-5 flex flex-wrap items-center justify-end gap-2.5 border-t border-[#F1F5F9] pt-4">
      <button
        type="button"
        disabled={submitting}
        onclick={() => (rejectFormOpen = !rejectFormOpen)}
        class="inline-flex items-center gap-1.5 rounded-lg border border-[#FECACA] bg-white px-4 py-2 text-sm font-medium text-[#B91C1C] transition-colors hover:bg-[#FEF2F2] disabled:opacity-50"
      >
        <span>Tolak Kasus</span>
      </button>

      <button
        type="button"
        disabled={submitting || !allTripsDecided || !responseDeadline}
        onclick={onApprove}
        class="inline-flex items-center gap-2 rounded-lg bg-[#176B73] px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-[#12565D] disabled:cursor-not-allowed disabled:opacity-50"
      >
        <DashboardIcon name="check" size={16} />
        <span>{submitting ? "Menyimpan..." : "Setujui Kasus"}</span>
      </button>
    </div>

    {#if rejectFormOpen}
      <div class="mt-4 rounded-xl border border-[#FECACA] bg-[#FEF2F2]/60 p-4">
        <label
          for="reject-note"
          class="block text-xs font-semibold text-[#991B1B]"
        >
          Catatan penolakan (wajib diisi)
        </label>
        <p class="mt-0.5 text-[11px] text-[#B91C1C]">
          Penolakan pertama meminta agen menyusun ulang opsi. Penolakan kedua memindahkan Kasus ke Perlu Penanganan Manual.
        </p>
        <textarea
          id="reject-note"
          rows="3"
          bind:value={rejectNote}
          disabled={submitting}
          placeholder="Contoh: Kapal pengganti sedang perawatan, mohon cari jadwal tunda akhir pekan."
          class="mt-2 w-full rounded-lg border border-[#FCA5A5] bg-white px-3 py-2 text-sm text-[#0F172A] placeholder:text-[#94A3B8] focus:border-[#DC2626] focus:outline-none"
        ></textarea>
        <div class="mt-3 flex items-center justify-end gap-2">
          <button
            type="button"
            disabled={submitting}
            onclick={() => {
              rejectFormOpen = false;
              rejectNote = "";
            }}
            class="rounded-lg border border-[#E5E7EB] bg-white px-3 py-1.5 text-xs font-medium text-[#475569] hover:bg-[#F8FAFC]"
          >
            Batal
          </button>
          <button
            type="button"
            disabled={submitting || !rejectNote.trim()}
            onclick={handleConfirmReject}
            class="rounded-lg bg-[#DC2626] px-3.5 py-1.5 text-xs font-medium text-white transition-colors hover:bg-[#B91C1C] disabled:cursor-not-allowed disabled:opacity-50"
          >
            {submitting ? "Mengirim..." : "Konfirmasi Penolakan"}
          </button>
        </div>
      </div>
    {/if}
  {:else if isAdminSubmittable}
    <div class="mt-4 flex flex-col gap-3 rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] p-4 sm:flex-row sm:items-center sm:justify-between">
      <div class="text-xs text-[#475569]">
        <p class="font-semibold text-[#0F172A]">Kasus siap diajukan ke Owner</p>
        <p class="mt-0.5">
          Setelah diajukan, Owner akan memilih Keputusan Trip dan mengesahkan pesan Outbox.
        </p>
      </div>
      <button
        type="button"
        disabled={submitting}
        onclick={onSubmitToOwner}
        class="inline-flex shrink-0 items-center gap-2 rounded-lg bg-[#176B73] px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-[#12565D] disabled:opacity-50"
      >
        <DashboardIcon name="approval" size={16} />
        <span>{submitting ? "Mengajukan..." : "Ajukan ke Owner"}</span>
      </button>
    </div>
  {:else}
    <div class="mt-4 rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] p-4 text-xs text-[#475569]">
      {#if !isOwner && status === "submitted"}
        <p class="font-semibold text-[#0F172A]">Menunggu keputusan Owner</p>
        <p class="mt-1">
          Kasus sudah diajukan. Hanya Owner yang dapat menyetujui atau menolak Kasus ini.
        </p>
      {:else if status === "awaiting_responses" || status === "approved"}
        <p class="font-semibold text-[#0F172A]">Kasus telah disetujui Owner</p>
        <p class="mt-1">
          Keputusan Trip dan nominal sudah terkunci. Tenggat Jawaban: {formatDateTimeId(savedDeadline)}.
        </p>
      {:else if status === "needs_manual_handling"}
        <p class="font-semibold text-[#991B1B]">Kasus masuk Perlu Penanganan Manual</p>
        <p class="mt-1">
          Agen tidak lagi memproses Kasus ini secara otomatis. Silakan koordinasikan penjadwalan ulang secara manual.
        </p>
      {:else if status === "rejected"}
        <p class="font-semibold text-[#991B1B]">Kasus ditolak Owner</p>
        <p class="mt-1">
          Menunggu agen menyusun ulang Opsi Trip berdasarkan catatan penolakan.
        </p>
      {:else}
        <p class="font-semibold text-[#0F172A]">Kasus selesai</p>
        <p class="mt-1">Seluruh tindak lanjut Kasus ini sudah selesai.</p>
      {/if}
    </div>
  {/if}
</section>
