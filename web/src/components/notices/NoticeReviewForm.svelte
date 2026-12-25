<!--
  NoticeReviewForm.svelte
  Form koreksi hasil bacaan Maklumat Pelayaran sebelum dikonfirmasi menjadi Pemicu.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import Card from "../ui/Card.svelte";
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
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

<Card>
  <div class="flex flex-wrap items-start justify-between gap-3">
    <div>
      <h3 class="text-sm font-bold text-[var(--ss-coastal)]">
        2. Periksa &amp; Koreksi Hasil Bacaan
      </h3>
      <p class="mt-0.5 text-xs text-[var(--ss-muted)]">
        ID Draf: <span class="font-mono text-[var(--ss-coastal)]">{noticeId}</span>. Ubah field yang kurang tepat sebelum konfirmasi.
      </p>
    </div>

    {#if confidence === "low"}
      <Badge tone="warning">Keyakinan rendah — periksa teliti</Badge>
    {:else if confidence === "high"}
      <Badge tone="success">Keyakinan tinggi</Badge>
    {/if}
  </div>

  {#if confidence === "low"}
    <div
      role="status"
      class="mt-4 flex items-start gap-2.5 rounded-[var(--ss-radius-control)] border border-[#f5dfa6] bg-[#fff4da] px-4 py-3 text-xs text-[#885311]"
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
      <legend class="text-xs font-semibold text-[var(--ss-coastal)]">
        Destinasi yang ditutup
      </legend>
      <p class="mt-0.5 text-[11px] text-[var(--ss-muted)]">
        Centang Destinasi Operator yang terdampak penutupan pada Maklumat Pelayaran.
      </p>

      {#if destinations.length === 0}
        <p class="mt-2 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] px-3.5 py-2.5 text-xs text-[var(--ss-muted)]">
          Belum ada Destinasi terdaftar untuk Operator ini.
        </p>
      {:else}
        <div class="mt-2.5 grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          {#each destinationItems as { dest, checked } (dest.id)}
            <label
              class="flex cursor-pointer items-start gap-2.5 rounded-[var(--ss-radius-control)] border p-3 transition-colors {checked
                ? 'border-[var(--ss-ocean)] bg-[#eef7f5]'
                : 'border-[var(--ss-line)] bg-white hover:border-[var(--ss-aqua)]'} {confirming ||
              confirmed
                ? 'cursor-not-allowed opacity-70'
                : ''}"
            >
              <input
                type="checkbox"
                {checked}
                onchange={() => toggleDestination(dest.id)}
                class="mt-0.5 h-4 w-4 rounded border-[var(--ss-line)] accent-[var(--ss-ocean)]"
              />
              <span class="min-w-0">
                <span class="block text-sm font-semibold text-[var(--ss-coastal)]">
                  {dest.name}
                </span>
                <span class="block text-[11px] text-[var(--ss-muted)]">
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
      <legend class="text-xs font-semibold text-[var(--ss-coastal)]">
        Jenis Kapal yang dilarang berlayar
      </legend>
      <p class="mt-0.5 text-[11px] text-[var(--ss-muted)]">
        Kosongkan bila larangan berlaku untuk semua Kapal yang menuju Destinasi terpilih, atau pilih jenis Kapal tertentu.
      </p>

      <div class="mt-2.5 grid grid-cols-1 gap-2.5 sm:grid-cols-3">
        {#each vesselTypeItems as { option, checked } (option.value)}
          <label
            class="flex cursor-pointer items-start gap-2.5 rounded-[var(--ss-radius-control)] border p-3 transition-colors {checked
              ? 'border-[var(--ss-ocean)] bg-[#eef7f5]'
              : 'border-[var(--ss-line)] bg-white hover:border-[var(--ss-aqua)]'} {confirming ||
            confirmed
              ? 'cursor-not-allowed opacity-70'
              : ''}"
          >
            <input
              type="checkbox"
              {checked}
              onchange={() => toggleVesselType(option.value)}
              class="mt-0.5 h-4 w-4 rounded border-[var(--ss-line)] accent-[var(--ss-ocean)]"
            />
            <span class="min-w-0">
              <span class="block text-sm font-semibold text-[var(--ss-coastal)]">
                {option.label}
              </span>
              <span class="block text-[11px] text-[var(--ss-muted)]">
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
          class="block text-xs font-semibold text-[var(--ss-coastal)]"
        >
          Berlaku mulai
        </label>
        <input
          id="notice-valid-from"
          type="datetime-local"
          bind:value={validFromLocal}
          disabled={confirming || confirmed}
          required
          class="mt-1.5 h-10 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none disabled:bg-[var(--ss-warm)]"
        />
      </div>

      <div>
        <label
          for="notice-valid-until"
          class="block text-xs font-semibold text-[var(--ss-coastal)]"
        >
          Berlaku sampai
        </label>
        <input
          id="notice-valid-until"
          type="datetime-local"
          bind:value={validUntilLocal}
          disabled={confirming || confirmed}
          required
          class="mt-1.5 h-10 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none disabled:bg-[var(--ss-warm)]"
        />
      </div>
    </div>

    {#if validationError && !confirmed}
      <div
        role="alert"
        class="flex items-center gap-2 rounded-[var(--ss-radius-control)] border border-[#f5c2c2] bg-[#ffeded] px-3.5 py-2.5 text-xs font-medium text-[#a63737]"
      >
        <DashboardIcon name="alert" size={15} class="shrink-0" />
        <span>{validationError}</span>
      </div>
    {/if}

    <!-- Ringkasan & tombol konfirmasi -->
    <div
      class="flex flex-col gap-3 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-4 sm:flex-row sm:items-center sm:justify-between"
    >
      <p class="text-xs text-[var(--ss-muted)]">
        Setelah dikonfirmasi, Maklumat Pelayaran resmi menjadi <strong class="text-[var(--ss-coastal)]">Pemicu</strong> dan sistem akan mencari Trip Terdampak untuk membuka Kasus.
      </p>

      <div class="flex shrink-0 flex-wrap items-center gap-2">
        {#if !confirmed}
          <Button
            size="sm"
            variant="secondary"
            onclick={onResetToParsed}
            disabled={confirming}
          >
            Reset ke hasil bacaan
          </Button>
          <Button
            size="sm"
            type="submit"
            loading={confirming}
            disabled={!canConfirm}
          >
            <DashboardIcon name="check" size={15} />
            <span>{confirming ? "Mengonfirmasi..." : "Konfirmasi & Buka Kasus"}</span>
          </Button>
        {/if}
      </div>
    </div>
  </form>
</Card>
