<!--
  NoticeUploadDropzone.svelte
  Area unggah foto atau PDF Maklumat Pelayaran dengan drag-and-drop,
  validasi ukuran/format, dan pratinjau berkas terpilih.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import Card from "../ui/Card.svelte";
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import {
    formatFileSize,
    NOTICE_FILE_ACCEPT,
    validateNoticeFile,
  } from "../../lib/api/sailingNotices";

  let {
    selectedFile = null,
    uploading = false,
    disabled = false,
    onSelectFile,
    onUpload,
    onClear,
  }: {
    selectedFile: File | null;
    uploading?: boolean;
    disabled?: boolean;
    onSelectFile: (file: File) => void;
    onUpload: () => void;
    onClear: () => void;
  } = $props();

  let fileInput = $state<HTMLInputElement | null>(null);
  let dragActive = $state(false);
  let localError = $state<string | null>(null);
  let previewUrl = $state<string | null>(null);

  const isImage = $derived(
    selectedFile !== null && selectedFile.type.startsWith("image/"),
  );

  $effect(() => {
    if (!selectedFile || !selectedFile.type.startsWith("image/")) {
      previewUrl = null;
      return;
    }

    const url = URL.createObjectURL(selectedFile);
    previewUrl = url;
    return () => {
      URL.revokeObjectURL(url);
    };
  });

  function handleIncomingFile(file: File | undefined) {
    if (!file) return;
    const error = validateNoticeFile(file);
    if (error) {
      localError = error;
      return;
    }
    localError = null;
    onSelectFile(file);
  }

  function handleInputChange(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    handleIncomingFile(input.files?.[0]);
    input.value = "";
  }

  function handleDrop(event: DragEvent) {
    event.preventDefault();
    dragActive = false;
    if (disabled || uploading) return;
    handleIncomingFile(event.dataTransfer?.files?.[0]);
  }

  function handleDragOver(event: DragEvent) {
    event.preventDefault();
    if (!disabled && !uploading) {
      dragActive = true;
    }
  }

  function handleDragLeave() {
    dragActive = false;
  }

  function openFilePicker() {
    if (disabled || uploading) return;
    fileInput?.click();
  }
</script>

<Card>
  <div class="flex flex-wrap items-start justify-between gap-2">
    <div>
      <h3 class="text-sm font-bold text-[var(--ss-coastal)]">
        1. Unggah Berkas Maklumat Pelayaran
      </h3>
      <p class="mt-0.5 text-xs text-[var(--ss-muted)]">
        Foto atau PDF surat KSOP/Syahbandar akan dibaca sistem sebelum Anda mengonfirmasinya menjadi Pemicu.
      </p>
    </div>
    <Badge tone="neutral">JPG · PNG · WebP · PDF (maks. 10 MB)</Badge>
  </div>

  <input
    bind:this={fileInput}
    type="file"
    accept={NOTICE_FILE_ACCEPT}
    onchange={handleInputChange}
    disabled={disabled || uploading}
    class="sr-only"
  />

  {#if !selectedFile}
    <div
      role="button"
      tabindex={disabled || uploading ? -1 : 0}
      onclick={openFilePicker}
      onkeydown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          openFilePicker();
        }
      }}
      ondrop={handleDrop}
      ondragover={handleDragOver}
      ondragleave={handleDragLeave}
      class="mt-4 flex cursor-pointer flex-col items-center justify-center rounded-[16px] border-2 border-dashed px-6 py-10 text-center transition-colors {dragActive
        ? 'border-[var(--ss-ocean)] bg-[#eef7f5]'
        : 'border-[var(--ss-line)] bg-[var(--ss-warm)] hover:border-[var(--ss-aqua)] hover:bg-[#eef7f5]/60'} {disabled ||
      uploading
        ? 'pointer-events-none opacity-60'
        : ''}"
    >
      <div
        class="flex h-12 w-12 items-center justify-center rounded-[var(--ss-radius-control)] bg-[var(--ss-mint)] text-[var(--ss-ocean)]"
      >
        <DashboardIcon name="document" size={22} />
      </div>
      <p class="mt-3 text-sm font-semibold text-[var(--ss-coastal)]">
        Tarik berkas ke sini atau klik untuk memilih
      </p>
      <p class="mt-1 text-xs text-[var(--ss-muted)]">
        Pastikan tulisan lokasi penutupan, jenis Kapal, dan tanggal berlaku terbaca jelas.
      </p>
    </div>
  {:else}
    <div
      class="mt-4 rounded-[16px] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-4"
    >
      <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div class="flex min-w-0 items-center gap-3">
          {#if isImage && previewUrl}
            <img
              src={previewUrl}
              alt="Pratinjau Maklumat Pelayaran"
              class="h-16 w-16 shrink-0 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white object-cover"
            />
          {:else}
            <div
              class="flex h-16 w-16 shrink-0 items-center justify-center rounded-[var(--ss-radius-control)] bg-[var(--ss-mint)] text-[var(--ss-ocean)]"
            >
              <DashboardIcon name="document" size={26} />
            </div>
          {/if}

          <div class="min-w-0">
            <p class="truncate text-sm font-semibold text-[var(--ss-coastal)]">
              {selectedFile.name}
            </p>
            <p class="mt-0.5 text-xs text-[var(--ss-muted)]">
              {selectedFile.type === "application/pdf" ? "Dokumen PDF" : "Gambar Maklumat"} · {formatFileSize(
                selectedFile.size,
              )}
            </p>
          </div>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="secondary"
            onclick={openFilePicker}
            disabled={uploading || disabled}
          >
            Ganti berkas
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onclick={() => {
              localError = null;
              onClear();
            }}
            disabled={uploading || disabled}
          >
            Hapus
          </Button>
          <Button
            size="sm"
            loading={uploading}
            disabled={disabled}
            onclick={onUpload}
          >
            <DashboardIcon name="agent" size={15} />
            <span>{uploading ? "Membaca Maklumat..." : "Baca Maklumat"}</span>
          </Button>
        </div>
      </div>

      {#if isImage && previewUrl}
        <div class="mt-4 overflow-hidden rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white">
          <img
            src={previewUrl}
            alt="Pratinjau lengkap Maklumat Pelayaran"
            class="max-h-72 w-full object-contain"
          />
        </div>
      {/if}
    </div>
  {/if}

  {#if localError}
    <div
      role="alert"
      class="mt-3 flex items-center gap-2 rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-[#ffeded] px-3.5 py-2.5 text-xs font-medium text-[#a63737]"
    >
      <DashboardIcon name="alert" size={15} class="shrink-0" />
      <span>{localError}</span>
    </div>
  {/if}
</Card>
