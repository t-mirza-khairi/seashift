<!--
  SailingNoticePage.svelte
  Layar unggah foto/PDF Maklumat Pelayaran, koreksi hasil bacaan,
  dan konfirmasi menjadi Pemicu untuk membuka Kasus.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import Card from "../components/ui/Card.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import Button from "../components/ui/Button.svelte";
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

<div class="grid grid-cols-1 gap-5">
  <!-- Header seksi Maklumat Pelayaran -->
  <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div>
      <h2 class="text-lg font-bold tracking-tight text-[var(--ss-coastal)]">
        Unggah Maklumat Pelayaran
      </h2>
      <p class="mt-1 text-sm text-[var(--ss-muted)]">
        {operatorName} · Unggah surat penutupan KSOP/Syahbandar, koreksi hasil bacaan, lalu konfirmasi menjadi Pemicu.
      </p>
    </div>

    {#if usingMockData}
      <Badge tone="info">Mode simulasi</Badge>
    {/if}
  </div>

  <!-- Stepper -->
  <ol
    aria-label="Tahapan unggah Maklumat Pelayaran"
    class="grid grid-cols-1 gap-3 sm:grid-cols-3"
  >
    {#each stepperItems as item (item.step)}
      <li
        class="flex items-center gap-3 rounded-[16px] border px-4 py-3.5 transition-colors {item.done
          ? 'border-[#b9e2cb] bg-[#e7f5ec]'
          : item.current
            ? 'border-[var(--ss-ocean)] bg-[#eef7f5]'
            : 'border-[var(--ss-line)] bg-[var(--ss-surface)]'}"
      >
        <span
          class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-xs font-bold {item.done
            ? 'bg-[var(--ss-success)] text-white'
            : item.current
              ? 'bg-[var(--ss-ocean)] text-white'
              : 'border border-[var(--ss-line)] bg-white text-[var(--ss-muted)]'}"
        >
          {#if item.done}
            <DashboardIcon name="check" size={14} />
          {:else}
            {item.step}
          {/if}
        </span>
        <div class="min-w-0">
          <p class="truncate text-xs font-bold text-[var(--ss-coastal)]">
            {item.title}
          </p>
          <p class="truncate text-[11px] text-[var(--ss-muted)]">{item.desc}</p>
        </div>
      </li>
    {/each}
  </ol>

  {#if errorMessage}
    <div
      role="alert"
      class="flex items-start justify-between gap-3 rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-[#ffeded] px-4 py-3 text-xs font-medium text-[#a63737]"
    >
      <div class="flex items-start gap-2">
        <DashboardIcon name="alert" size={16} class="mt-0.5 shrink-0" />
        <span>{errorMessage}</span>
      </div>
      <Button
        size="sm"
        variant="ghost"
        aria-label="Tutup pesan error"
        onclick={() => (errorMessage = null)}
      >
        <DashboardIcon name="close" size={14} />
      </Button>
    </div>
  {/if}

  {#if confirmedCaseId}
    <Card class="!border-[#b9e2cb] !bg-[#e7f5ec]">
      <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div class="flex items-start gap-3">
          <div
            class="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--ss-radius-control)] bg-[var(--ss-success)] text-white"
          >
            <DashboardIcon name="check" size={18} />
          </div>
          <div>
            <h3 class="text-sm font-bold text-[#216843]">
              Maklumat Pelayaran dikonfirmasi &amp; Kasus dibuka
            </h3>
            <p class="mt-1 text-xs text-[#216843]/90">
              Kasus <span class="font-mono font-semibold">{confirmedCaseId}</span> telah dibuat. Agen mulai menyusun Opsi Trip dan Simulasi Kas untuk Trip Terdampak.
            </p>
          </div>
        </div>

        <div class="flex shrink-0 flex-wrap items-center gap-2">
          <Button size="sm" variant="secondary" onclick={handleClearFile}>
            Unggah Maklumat lain
          </Button>
          {#if onOpenCase}
            <Button size="sm" onclick={() => onOpenCase(confirmedCaseId!)}>
              <span>Buka Kasus di Persetujuan</span>
              <DashboardIcon name="arrow-up-right" size={15} />
            </Button>
          {/if}
        </div>
      </div>
    </Card>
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
      <Card>
        <p role="status" class="text-xs text-[var(--ss-muted)]">
          Memuat daftar Destinasi Operator...
        </p>
      </Card>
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
