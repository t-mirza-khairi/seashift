<script lang="ts">
  import Card from "../ui/Card.svelte";
  import Button from "../ui/Button.svelte";
  import Badge from "../ui/Badge.svelte";
  import { ApiError } from "../../lib/api/client";
  import type { UserRole } from "../../lib/api/auth";
  import {
    getCancellationPolicy,
    updateCancellationPolicy,
    type CancelDefaultChoice,
  } from "../../lib/api/master";

  let {
    role,
    live = false,
  }: {
    role?: UserRole;
    live?: boolean;
  } = $props();

  let weatherRefundPct = $state(100);
  let voucherValuePct = $state(110);
  let voucherValidDays = $state(180);
  let cancelDefaultChoice = $state<CancelDefaultChoice>("voucher");

  let loading = $state(false);
  let saving = $state(false);
  let errorMsg = $state("");
  let successMsg = $state("");

  const isOwner = $derived(role === "owner");

  async function loadPolicy(signal?: AbortSignal) {
    loading = true;
    errorMsg = "";
    try {
      const data = await getCancellationPolicy(signal);
      weatherRefundPct = data.weather_refund_pct;
      voucherValuePct = data.voucher_value_pct;
      voucherValidDays = data.voucher_valid_days;
      cancelDefaultChoice = data.cancel_default_choice;
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      errorMsg = err instanceof ApiError ? err.message : "Gagal memuat Kebijakan Pembatalan.";
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!live) return;
    const controller = new AbortController();
    void loadPolicy(controller.signal);
    return () => controller.abort();
  });

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!live || saving) return;

    saving = true;
    errorMsg = "";
    successMsg = "";
    try {
      const updated = await updateCancellationPolicy({
        weather_refund_pct: Number(weatherRefundPct),
        voucher_value_pct: Number(voucherValuePct),
        voucher_valid_days: Number(voucherValidDays),
        cancel_default_choice: cancelDefaultChoice,
      });
      weatherRefundPct = updated.weather_refund_pct;
      voucherValuePct = updated.voucher_value_pct;
      voucherValidDays = updated.voucher_valid_days;
      cancelDefaultChoice = updated.cancel_default_choice;
      successMsg = "Kebijakan Pembatalan berhasil disimpan.";
    } catch (err) {
      errorMsg = err instanceof ApiError ? err.message : "Gagal menyimpan Kebijakan Pembatalan.";
    } finally {
      saving = false;
    }
  }
</script>

<Card>
  <div class="flex flex-wrap items-start justify-between gap-2">
    <div>
      <h2 class="text-base font-bold text-[var(--ss-coastal)]">Kebijakan Pembatalan</h2>
      <p class="mt-1 text-sm text-[var(--ss-muted)]">
        Aturan refund cuaca, nilai voucher, dan Pilihan Bawaan saat Peserta tidak menjawab hingga Tenggat Jawaban.
      </p>
    </div>
    <Badge tone={isOwner ? "info" : "neutral"}>
      {isOwner ? "Dapat diubah Owner" : "Hanya lihat (Admin Ops)"}
    </Badge>
  </div>

  {#if !live}
    <p class="mt-4 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] px-3.5 py-2.5 text-xs text-[var(--ss-muted)]">
      Masuk sebagai Owner untuk melihat dan mengubah Kebijakan Pembatalan dari server.
    </p>
  {:else if loading}
    <p role="status" class="mt-4 text-sm text-[var(--ss-muted)]">Memuat Kebijakan Pembatalan...</p>
  {:else}
    <form onsubmit={handleSubmit} class="mt-4 space-y-4" novalidate>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div>
          <label for="policy-refund-pct" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Persentase Refund Cuaca (%)
          </label>
          <input
            id="policy-refund-pct"
            type="number"
            min="0"
            max="100"
            step="1"
            bind:value={weatherRefundPct}
            disabled={!isOwner || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)] disabled:text-[var(--ss-muted)]"
          />
          <p class="mt-1 text-[11px] text-[var(--ss-muted)]">Rentang 0 sampai 100% dari harga tiket.</p>
        </div>

        <div>
          <label for="policy-voucher-pct" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Nilai Voucher (%)
          </label>
          <input
            id="policy-voucher-pct"
            type="number"
            min="0"
            step="1"
            bind:value={voucherValuePct}
            disabled={!isOwner || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)] disabled:text-[var(--ss-muted)]"
          />
          <p class="mt-1 text-[11px] text-[var(--ss-muted)]">Contoh: 110 untuk bonus 10% dari nilai bayar.</p>
        </div>

        <div>
          <label for="policy-voucher-days" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Masa Berlaku Voucher (hari)
          </label>
          <input
            id="policy-voucher-days"
            type="number"
            min="1"
            step="1"
            bind:value={voucherValidDays}
            disabled={!isOwner || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)] disabled:text-[var(--ss-muted)]"
          />
          <p class="mt-1 text-[11px] text-[var(--ss-muted)]">Minimal 1 hari sejak voucher diterbitkan.</p>
        </div>

        <div>
          <label for="policy-default-choice" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Pilihan Bawaan Pembatalan
          </label>
          <select
            id="policy-default-choice"
            bind:value={cancelDefaultChoice}
            disabled={!isOwner || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)] disabled:text-[var(--ss-muted)]"
          >
            <option value="voucher">Voucher</option>
            <option value="refund">Refund tunai</option>
          </select>
          <p class="mt-1 text-[11px] text-[var(--ss-muted)]">Dipakai otomatis jika Peserta melewati Tenggat Jawaban.</p>
        </div>
      </div>

      {#if errorMsg}
        <p
          role="alert"
          class="rounded-[var(--ss-radius-control)] border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs font-medium text-red-700"
        >
          {errorMsg}
        </p>
      {/if}

      {#if successMsg}
        <p
          role="status"
          class="rounded-[var(--ss-radius-control)] border border-[#48A9A6]/40 bg-[#D5E9E3]/70 px-3.5 py-2.5 text-xs font-medium text-[var(--ss-coastal)]"
        >
          {successMsg}
        </p>
      {/if}

      {#if isOwner}
        <div class="flex flex-wrap items-center gap-2">
          <Button type="submit" loading={saving}>
            {saving ? "Menyimpan..." : "Simpan Kebijakan"}
          </Button>
          <Button variant="secondary" onclick={() => loadPolicy()} disabled={saving}>
            Muat ulang
          </Button>
        </div>
      {:else}
        <p class="text-xs text-[var(--ss-muted)]">
          Hanya Owner yang dapat mengubah Kebijakan Pembatalan.
        </p>
      {/if}
    </form>
  {/if}
</Card>
