<!--
  SailingNoticePage.svelte
  Layar unggah foto/PDF Maklumat Pelayaran, koreksi hasil bacaan,
  dan konfirmasi menjadi Pemicu untuk membuka Kasus.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import NoticeUploadDropzone from "../components/notices/NoticeUploadDropzone.svelte";
  import NoticeReviewForm from "../components/notices/NoticeReviewForm.svelte";
  import type { AuthSession } from "../lib/api/auth";
  import type { DataSource } from "../lib/api/cases";
  import { ApiError } from "../lib/api/client";
  import {
    confirmSailingNotice,
    listDestinations,
    uploadSailingNotice,
    type DestinationOption,
    type NoticeCorrection,
    type SailingNoticeDraft,
    type VesselType,
  } from "../lib/api/sailingNotices";

  let {
    session = null,
    onOpenCase,
  }: {
    session?: AuthSession | null;
    onOpenCase?: (caseId: string) => void;
  } = $props();

  const operatorName = $derived(session?.operator.name ?? "Sabang Explorer");

  let destinations = $state<DestinationOption[]>([]);
  let loadingDestinations = $state(true);

  let selectedFile = $state<File | null>(null);
  let draft = $state<SailingNoticeDraft | null>(null);
  let draftSource = $state<DataSource>("api");
  let destinationsSource = $state<DataSource>("api");

  let selectedDestinationIds = $state<string[]>([]);
  let selectedVesselTypes = $state<VesselType[]>([]);
  let validFromLocal = $state("");
  let validUntilLocal = $state("");

  let uploading = $state(false);
  let confirming = $state(false);
  let confirmedCaseId = $state<string | null>(null);
  let errorMessage = $state<string | null>(null);

  const activeStep = $derived(
    confirmedCaseId ? 3 : draft ? 2 : 1,
  );
  const usingMockData = $derived(
    draft !== null ? draftSource === "mock" : destinationsSource === "mock",
  );
  const stepperItems = $derived(
    [
      { step: 1, title: "Unggah berkas", desc: "Foto atau PDF Maklumat" },
      { step: 2, title: "Koreksi bacaan", desc: "Destinasi, Kapal, dan waktu" },
      { step: 3, title: "Konfirmasi Pemicu", desc: "Kasus dibuka untuk Trip Terdampak" },
    ].map((item) => {
      const done =
        activeStep > item.step || (item.step === 3 && confirmedCaseId !== null);
      return {
        ...item,
        done,
        current: activeStep === item.step && !done,
      };
    }),
  );

  function toDatetimeLocalValue(iso: string): string {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return "";
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
  }

  function hydrateFormFromDraft(nextDraft: SailingNoticeDraft) {
    selectedDestinationIds = [...nextDraft.parsed.closed_destination_ids];
    selectedVesselTypes = [...nextDraft.parsed.closed_vessel_types];
    validFromLocal = toDatetimeLocalValue(nextDraft.parsed.valid_from);
    validUntilLocal = toDatetimeLocalValue(nextDraft.parsed.valid_until);
  }

  function handleSelectFile(file: File) {
    selectedFile = file;
    draft = null;
    confirmedCaseId = null;
    errorMessage = null;
  }

  function handleClearFile() {
    selectedFile = null;
    draft = null;
    confirmedCaseId = null;
    errorMessage = null;
    selectedDestinationIds = [];
    selectedVesselTypes = [];
    validFromLocal = "";
    validUntilLocal = "";
  }

  async function handleUpload() {
    if (!selectedFile || uploading) return;
    uploading = true;
    errorMessage = null;
    confirmedCaseId = null;

    try {
      const result = await uploadSailingNotice(selectedFile, destinations);
      draft = result.data;
      draftSource = result.source;
      hydrateFormFromDraft(result.data);
    } catch (error) {
      errorMessage =
        error instanceof ApiError
          ? error.message
          : "Gagal membaca berkas Maklumat Pelayaran. Silakan coba lagi.";
    } finally {
      uploading = false;
    }
  }

  function handleResetToParsed() {
    if (!draft) return;
    hydrateFormFromDraft(draft);
    errorMessage = null;
  }

  async function handleConfirm(correction: NoticeCorrection) {
    if (!draft || confirming) return;
    confirming = true;
    errorMessage = null;

    try {
      const result = await confirmSailingNotice(draft.id, correction, {
        preferMock: draftSource === "mock",
      });
      confirmedCaseId = result.data.case_id;
      draft = {
        ...draft,
        status: "confirmed",
        parsed: {
          ...draft.parsed,
          ...correction,
        },
      };
    } catch (error) {
      errorMessage =
        error instanceof ApiError
          ? error.message
          : "Gagal mengonfirmasi Maklumat Pelayaran. Silakan coba lagi.";
    } finally {
      confirming = false;
    }
  }

  onMount(() => {
    const controller = new AbortController();
    void (async () => {
      try {
        const result = await listDestinations(controller.signal);
        destinations = result.data;
        destinationsSource = result.source;
      } catch (error) {
        if (error instanceof ApiError && error.code === "aborted") return;
        errorMessage =
          error instanceof ApiError
            ? error.message
            : "Gagal memuat daftar Destinasi Operator.";
      } finally {
        loadingDestinations = false;
      }
    })();

    return () => controller.abort();
  });
</script>

<div class="space-y-6">
  <!-- Header -->
  <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div>
      <h1 class="text-2xl font-bold tracking-tight text-[#0F172A]">
        Unggah Maklumat Pelayaran
      </h1>
      <p class="mt-1 text-sm text-[#64748B]">
        {operatorName} · Unggah surat penutupan KSOP/Syahbandar, koreksi hasil bacaan, lalu konfirmasi menjadi Pemicu.
      </p>
    </div>

    {#if usingMockData}
      <span
        class="inline-flex w-fit items-center gap-1.5 rounded-full border border-[#E2E8F0] bg-[#F8FAFC] px-3 py-1 text-xs font-medium text-[#475569]"
      >
        <span class="h-1.5 w-1.5 rounded-full bg-[#176B73]"></span>
        Mode simulasi (kontrak OpenAPI)
      </span>
    {/if}
  </div>

  <!-- Stepper -->
  <ol
    aria-label="Tahapan unggah Maklumat Pelayaran"
    class="grid grid-cols-1 gap-2 sm:grid-cols-3"
  >
    {#each stepperItems as item (item.step)}
      <li
        class="flex items-center gap-3 rounded-xl border px-4 py-3 {item.done
          ? 'border-[#A7F3D0] bg-[#ECFDF5]/60'
          : item.current
            ? 'border-[#176B73] bg-[#F0F7F7]/60'
            : 'border-[#E5E7EB] bg-white'}"
      >
        <span
          class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-bold {item.done
            ? 'bg-[#059669] text-white'
            : item.current
              ? 'bg-[#176B73] text-white'
              : 'border border-[#CBD5E1] bg-white text-[#64748B]'}"
        >
          {#if item.done}
            <DashboardIcon name="check" size={14} />
          {:else}
            {item.step}
          {/if}
        </span>
        <div class="min-w-0">
          <p class="truncate text-xs font-semibold text-[#0F172A]">
            {item.title}
          </p>
          <p class="truncate text-[11px] text-[#64748B]">{item.desc}</p>
        </div>
      </li>
    {/each}
  </ol>

  {#if errorMessage}
    <div
      role="alert"
      class="flex items-start justify-between gap-3 rounded-xl border border-[#FECACA] bg-[#FEF2F2] px-4 py-3 text-xs text-[#B91C1C]"
    >
      <div class="flex items-start gap-2">
        <DashboardIcon name="alert" size={16} class="mt-0.5 shrink-0" />
        <span>{errorMessage}</span>
      </div>
      <button
        type="button"
        aria-label="Tutup pesan error"
        onclick={() => (errorMessage = null)}
        class="rounded p-0.5 text-[#B91C1C] hover:bg-white/60"
      >
        <DashboardIcon name="close" size={14} />
      </button>
    </div>
  {/if}

  {#if confirmedCaseId}
    <section
      aria-label="Maklumat Pelayaran dikonfirmasi"
      class="rounded-xl border border-[#A7F3D0] bg-[#ECFDF5] p-5"
    >
      <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div class="flex items-start gap-3">
          <div
            class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-[#059669] text-white"
          >
            <DashboardIcon name="check" size={18} />
          </div>
          <div>
            <h2 class="text-sm font-semibold text-[#065F46]">
              Maklumat Pelayaran dikonfirmasi &amp; Kasus dibuka
            </h2>
            <p class="mt-1 text-xs text-[#047857]">
              Kasus <span class="font-mono font-semibold">{confirmedCaseId}</span> telah dibuat. Agen mulai menyusun Opsi Trip dan Simulasi Kas untuk Trip Terdampak.
            </p>
          </div>
        </div>

        <div class="flex shrink-0 flex-wrap items-center gap-2">
          <button
            type="button"
            onclick={handleClearFile}
            class="rounded-lg border border-[#A7F3D0] bg-white px-3.5 py-2 text-xs font-medium text-[#065F46] transition-colors hover:bg-[#F0FDF4]"
          >
            Unggah Maklumat lain
          </button>
          {#if onOpenCase}
            <button
              type="button"
              onclick={() => onOpenCase(confirmedCaseId!)}
              class="inline-flex items-center gap-1.5 rounded-lg bg-[#176B73] px-4 py-2 text-xs font-semibold text-white transition-colors hover:bg-[#12565D]"
            >
              <span>Buka Kasus di Persetujuan</span>
              <DashboardIcon name="arrow-up-right" size={15} />
            </button>
          {/if}
        </div>
      </div>
    </section>
  {/if}

  <!-- Langkah 1: Unggah -->
  <NoticeUploadDropzone
    {selectedFile}
    {uploading}
    disabled={confirming || confirmedCaseId !== null}
    onSelectFile={handleSelectFile}
    onUpload={handleUpload}
    onClear={handleClearFile}
  />

  <!-- Langkah 2: Koreksi & Konfirmasi -->
  {#if draft}
    {#if loadingDestinations}
      <div
        role="status"
        class="rounded-xl border border-[#E5E7EB] bg-white p-5 text-xs text-[#64748B]"
      >
        Memuat daftar Destinasi Operator...
      </div>
    {:else}
      <NoticeReviewForm
        noticeId={draft.id}
        confidence={draft.parsed.confidence}
        {destinations}
        bind:selectedDestinationIds
        bind:selectedVesselTypes
        bind:validFromLocal
        bind:validUntilLocal
        {confirming}
        confirmed={confirmedCaseId !== null}
        onResetToParsed={handleResetToParsed}
        onConfirm={handleConfirm}
      />
    {/if}
  {/if}
</div>
