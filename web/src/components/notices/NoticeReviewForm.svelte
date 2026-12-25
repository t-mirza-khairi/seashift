<!--
  NoticeReviewForm.svelte
  Form koreksi hasil bacaan Maklumat Pelayaran sebelum dikonfirmasi menjadi Pemicu.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import {
    VESSEL_TYPE_OPTIONS,
    validateNoticeCorrection,
    type DestinationOption,
    type NoticeConfidence,
    type NoticeCorrection,
    type VesselType,
  } from "../../lib/api/sailingNotices";

  let {
    noticeId,
    confidence = undefined,
    destinations,
    selectedDestinationIds = $bindable<string[]>([]),
    selectedVesselTypes = $bindable<VesselType[]>([]),
    validFromLocal = $bindable(""),
    validUntilLocal = $bindable(""),
    confirming = false,
    confirmed = false,
    onResetToParsed,
    onConfirm,
  }: {
    noticeId: string;
    confidence?: NoticeConfidence;
    destinations: DestinationOption[];
    selectedDestinationIds: string[];
    selectedVesselTypes: VesselType[];
    validFromLocal: string;
    validUntilLocal: string;
    confirming?: boolean;
    confirmed?: boolean;
    onResetToParsed: () => void;
    onConfirm: (correction: NoticeCorrection) => void;
  } = $props();

  function toIso(localValue: string): string {
    if (!localValue) return "";
    const parsed = new Date(localValue);
    if (Number.isNaN(parsed.getTime())) return "";
    return parsed.toISOString();
  }

  const currentCorrection = $derived<NoticeCorrection>({
    closed_destination_ids: selectedDestinationIds,
    closed_vessel_types: selectedVesselTypes,
    valid_from: toIso(validFromLocal),
    valid_until: toIso(validUntilLocal),
  });

  const validationError = $derived(validateNoticeCorrection(currentCorrection));
  const canConfirm = $derived(!confirming && !confirmed && validationError === null);

  const destinationItems = $derived(
    destinations.map((dest) => ({
      dest,
      checked: selectedDestinationIds.includes(dest.id),
    })),
  );

  const vesselTypeItems = $derived(
    VESSEL_TYPE_OPTIONS.map((option) => ({
      option,
      checked: selectedVesselTypes.includes(option.value),
    })),
  );

  function toggleDestination(id: string) {
    if (confirmed || confirming) return;
    if (selectedDestinationIds.includes(id)) {
      selectedDestinationIds = selectedDestinationIds.filter((item) => item !== id);
    } else {
      selectedDestinationIds = [...selectedDestinationIds, id];
    }
  }

  function toggleVesselType(vesselType: VesselType) {
    if (confirmed || confirming) return;
    if (selectedVesselTypes.includes(vesselType)) {
      selectedVesselTypes = selectedVesselTypes.filter((item) => item !== vesselType);
    } else {
      selectedVesselTypes = [...selectedVesselTypes, vesselType];
    }
  }

  function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!canConfirm) return;
    onConfirm(currentCorrection);
  }
</script>

<section
  aria-label="Koreksi Hasil Bacaan Maklumat"
  class="rounded-xl border border-[#E5E7EB] bg-white p-5"
>
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h2 class="text-sm font-semibold text-[#0F172A]">
        2. Periksa &amp; Koreksi Hasil Bacaan
      </h2>
      <p class="mt-0.5 text-xs text-[#64748B]">
        ID Draf: <span class="font-mono text-[#334155]">{noticeId}</span>. Ubah field yang kurang tepat sebelum konfirmasi.
      </p>
    </div>

    {#if confidence === "low"}
      <span
        class="inline-flex items-center gap-1.5 rounded-full border border-[#FDE68A] bg-[#FFFBEB] px-3 py-1 text-xs font-semibold text-[#92400E]"
      >
        <DashboardIcon name="alert" size={14} />
        <span>Keyakinan rendah — periksa teliti</span>
      </span>
    {:else if confidence === "high"}
      <span
        class="inline-flex items-center gap-1.5 rounded-full border border-[#A7F3D0] bg-[#ECFDF5] px-3 py-1 text-xs font-semibold text-[#047857]"
      >
        <DashboardIcon name="check" size={14} />
        <span>Keyakinan tinggi</span>
      </span>
    {/if}
  </div>

  {#if confidence === "low"}
    <div
      role="status"
      class="mt-4 flex items-start gap-2.5 rounded-lg border border-[#FDE68A] bg-[#FFFBEB] px-4 py-3 text-xs text-[#92400E]"
    >
      <DashboardIcon name="alert" size={16} class="mt-0.5 shrink-0" />
      <p>
        Dokumen terlihat kurang jelas atau sebagian informasi meragukan. Pastikan Destinasi, jenis Kapal, dan masa berlaku sudah sesuai isi surat KSOP/Syahbandar.
      </p>
    </div>
  {/if}

  <form onsubmit={handleSubmit} class="mt-5 space-y-6">
    <!-- Destinasi yang ditutup -->
    <fieldset disabled={confirming || confirmed}>
      <legend class="text-xs font-semibold text-[#334155]">
        Destinasi yang ditutup
      </legend>
      <p class="mt-0.5 text-[11px] text-[#64748B]">
        Centang Destinasi Operator yang terdampak penutupan pada Maklumat Pelayaran.
      </p>

      {#if destinations.length === 0}
        <p class="mt-2 rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] px-3.5 py-2.5 text-xs text-[#64748B]">
          Belum ada Destinasi terdaftar untuk Operator ini.
        </p>
      {:else}
        <div class="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-2">
          {#each destinationItems as { dest, checked } (dest.id)}
            <label
              class="flex cursor-pointer items-start gap-2.5 rounded-lg border p-3 transition-colors {checked
                ? 'border-[#176B73] bg-[#F0F7F7]/60'
                : 'border-[#E5E7EB] bg-white hover:border-[#CBD5E1]'} {confirming ||
              confirmed
                ? 'cursor-not-allowed opacity-70'
                : ''}"
            >
              <input
                type="checkbox"
                {checked}
                onchange={() => toggleDestination(dest.id)}
                class="mt-0.5 h-4 w-4 rounded border-[#CBD5E1] accent-[#176B73]"
              />
              <span class="min-w-0">
                <span class="block text-sm font-medium text-[#0F172A]">
                  {dest.name}
                </span>
                <span class="block text-[11px] text-[#64748B]">
                  Kode Perairan: {dest.sea_area_code}
                </span>
              </span>
            </label>
          {/each}
        </div>
      {/if}
    </fieldset>

    <!-- Jenis Kapal yang ditutup -->
    <fieldset disabled={confirming || confirmed}>
      <legend class="text-xs font-semibold text-[#334155]">
        Jenis Kapal yang dilarang berlayar
      </legend>
      <p class="mt-0.5 text-[11px] text-[#64748B]">
        Kosongkan bila larangan berlaku untuk semua Kapal yang menuju Destinasi terpilih, atau pilih jenis Kapal tertentu.
      </p>

      <div class="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-3">
        {#each vesselTypeItems as { option, checked } (option.value)}
          <label
            class="flex cursor-pointer items-start gap-2.5 rounded-lg border p-3 transition-colors {checked
              ? 'border-[#176B73] bg-[#F0F7F7]/60'
              : 'border-[#E5E7EB] bg-white hover:border-[#CBD5E1]'} {confirming ||
            confirmed
              ? 'cursor-not-allowed opacity-70'
              : ''}"
          >
            <input
              type="checkbox"
              {checked}
              onchange={() => toggleVesselType(option.value)}
              class="mt-0.5 h-4 w-4 rounded border-[#CBD5E1] accent-[#176B73]"
            />
            <span class="min-w-0">
              <span class="block text-sm font-medium text-[#0F172A]">
                {option.label}
              </span>
              <span class="block text-[11px] text-[#64748B]">
                {option.description}
              </span>
            </span>
          </label>
        {/each}
      </div>
    </fieldset>

    <!-- Masa berlaku -->
    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      <div>
        <label
          for="notice-valid-from"
          class="block text-xs font-semibold text-[#334155]"
        >
          Berlaku mulai
        </label>
        <input
          id="notice-valid-from"
          type="datetime-local"
          bind:value={validFromLocal}
          disabled={confirming || confirmed}
          required
          class="mt-1.5 h-10 w-full rounded-lg border border-[#E5E7EB] bg-white px-3 text-sm text-[#0F172A] focus:border-[#176B73] focus:outline-none disabled:bg-[#F8FAFC]"
        />
      </div>

      <div>
        <label
          for="notice-valid-until"
          class="block text-xs font-semibold text-[#334155]"
        >
          Berlaku sampai
        </label>
        <input
          id="notice-valid-until"
          type="datetime-local"
          bind:value={validUntilLocal}
          disabled={confirming || confirmed}
          required
          class="mt-1.5 h-10 w-full rounded-lg border border-[#E5E7EB] bg-white px-3 text-sm text-[#0F172A] focus:border-[#176B73] focus:outline-none disabled:bg-[#F8FAFC]"
        />
      </div>
    </div>

    {#if validationError && !confirmed}
      <div
        role="alert"
        class="flex items-center gap-2 rounded-lg border border-[#FECACA] bg-[#FEF2F2] px-3.5 py-2.5 text-xs text-[#B91C1C]"
      >
        <DashboardIcon name="alert" size={15} class="shrink-0" />
        <span>{validationError}</span>
      </div>
    {/if}

    <!-- Ringkasan & tombol konfirmasi -->
    <div
      class="flex flex-col gap-3 rounded-lg border border-[#E5E7EB] bg-[#F8FAFC] p-4 sm:flex-row sm:items-center sm:justify-between"
    >
      <p class="text-xs text-[#475569]">
        Setelah dikonfirmasi, Maklumat Pelayaran resmi menjadi <strong class="text-[#0F172A]">Pemicu</strong> dan sistem akan mencari Trip Terdampak untuk membuka Kasus.
      </p>

      <div class="flex shrink-0 flex-wrap items-center gap-2">
        {#if !confirmed}
          <button
            type="button"
            onclick={onResetToParsed}
            disabled={confirming}
            class="rounded-lg border border-[#E5E7EB] bg-white px-3.5 py-2 text-xs font-medium text-[#334155] transition-colors hover:bg-[#F1F5F9] disabled:opacity-50"
          >
            Reset ke hasil bacaan
          </button>
          <button
            type="submit"
            disabled={!canConfirm}
            class="inline-flex items-center gap-1.5 rounded-lg bg-[#176B73] px-4 py-2 text-xs font-semibold text-white transition-colors hover:bg-[#12565D] disabled:cursor-not-allowed disabled:opacity-50"
          >
            <DashboardIcon name="check" size={15} />
            <span>{confirming ? "Mengonfirmasi..." : "Konfirmasi & Buka Kasus"}</span>
          </button>
        {/if}
      </div>
    </div>
  </form>
</section>
