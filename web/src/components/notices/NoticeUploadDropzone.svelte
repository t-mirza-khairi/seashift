<!--
  NoticeUploadDropzone.svelte
  Area unggah foto atau PDF Maklumat Pelayaran dengan drag-and-drop,
  validasi ukuran/format, dan pratinjau berkas terpilih.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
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

<section
  aria-label="Unggah Maklumat Pelayaran"
  class="rounded-xl border border-[#E5E7EB] bg-white p-5"
>
  <div class="flex flex-wrap items-start justify-between gap-2">
    <div>
      <h2 class="text-sm font-semibold text-[#0F172A]">
        1. Unggah Berkas Maklumat Pelayaran
      </h2>
      <p class="mt-0.5 text-xs text-[#64748B]">
        Foto atau PDF surat KSOP/Syahbandar akan dibaca sistem sebelum Anda mengonfirmasinya menjadi Pemicu.
      </p>
    </div>
    <span
      class="inline-flex items-center rounded-md border border-[#E2E8F0] bg-[#F8FAFC] px-2.5 py-1 text-[11px] font-medium text-[#475569]"
    >
      JPG · PNG · WebP · PDF (maks. 10 MB)
    </span>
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
      class="mt-4 flex cursor-pointer flex-col items-center justify-center rounded-xl border-2 border-dashed px-6 py-10 text-center transition-colors {dragActive
        ? 'border-[#176B73] bg-[#F0F7F7]'
        : 'border-[#CBD5E1] bg-[#F8FAFC] hover:border-[#176B73] hover:bg-[#F0F7F7]/50'} {disabled ||
      uploading
        ? 'pointer-events-none opacity-60'
        : ''}"
    >
      <div
        class="flex h-11 w-11 items-center justify-center rounded-xl border border-[#E2E8F0] bg-white text-[#176B73]"
      >
        <DashboardIcon name="document" size={22} />
      </div>
      <p class="mt-3 text-sm font-semibold text-[#0F172A]">
        Tarik berkas ke sini atau klik untuk memilih
      </p>
      <p class="mt-1 text-xs text-[#64748B]">
        Pastikan tulisan lokasi penutupan, jenis Kapal, dan tanggal berlaku terbaca jelas.
      </p>
    </div>
  {:else}
    <div
      class="mt-4 rounded-xl border border-[#E5E7EB] bg-[#F8FAFC] p-4"
    >
      <div class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div class="flex min-w-0 items-center gap-3">
          {#if isImage && previewUrl}
            <img
              src={previewUrl}
              alt="Pratinjau Maklumat Pelayaran"
              class="h-16 w-16 shrink-0 rounded-lg border border-[#E2E8F0] bg-white object-cover"
            />
          {:else}
            <div
              class="flex h-16 w-16 shrink-0 items-center justify-center rounded-lg border border-[#E2E8F0] bg-white text-[#176B73]"
            >
              <DashboardIcon name="document" size={26} />
            </div>
          {/if}

          <div class="min-w-0">
            <p class="truncate text-sm font-semibold text-[#0F172A]">
              {selectedFile.name}
            </p>
            <p class="mt-0.5 text-xs text-[#64748B]">
              {selectedFile.type === "application/pdf" ? "Dokumen PDF" : "Gambar Maklumat"} · {formatFileSize(
                selectedFile.size,
              )}
            </p>
          </div>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onclick={openFilePicker}
            disabled={uploading || disabled}
            class="rounded-lg border border-[#E5E7EB] bg-white px-3 py-1.5 text-xs font-medium text-[#334155] transition-colors hover:bg-[#F1F5F9] disabled:opacity-50"
          >
            Ganti berkas
          </button>
          <button
            type="button"
            onclick={() => {
              localError = null;
              onClear();
            }}
            disabled={uploading || disabled}
            class="rounded-lg border border-[#E5E7EB] bg-white px-3 py-1.5 text-xs font-medium text-[#64748B] transition-colors hover:text-[#B91C1C] disabled:opacity-50"
          >
            Hapus
          </button>
          <button
            type="button"
            onclick={onUpload}
            disabled={uploading || disabled}
            class="inline-flex items-center gap-1.5 rounded-lg bg-[#176B73] px-4 py-1.5 text-xs font-semibold text-white transition-colors hover:bg-[#12565D] disabled:cursor-not-allowed disabled:opacity-60"
          >
            <DashboardIcon name="agent" size={15} />
            <span>{uploading ? "Membaca Maklumat..." : "Baca Maklumat"}</span>
          </button>
        </div>
      </div>

      {#if isImage && previewUrl}
        <div class="mt-4 overflow-hidden rounded-lg border border-[#E2E8F0] bg-white">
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
      class="mt-3 flex items-center gap-2 rounded-lg border border-[#FECACA] bg-[#FEF2F2] px-3.5 py-2.5 text-xs text-[#B91C1C]"
    >
      <DashboardIcon name="alert" size={15} class="shrink-0" />
      <span>{localError}</span>
    </div>
  {/if}
</section>
