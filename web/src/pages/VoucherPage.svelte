<script lang="ts">
  import Badge from "../components/ui/Badge.svelte";
  import Button from "../components/ui/Button.svelte";
  import Card from "../components/ui/Card.svelte";
  import { ApiError } from "../lib/api/client";
  import { fetchVouchers } from "../lib/api/finance";
  import { toVoucherRows } from "../lib/finance";
  import { isEndpointMissing } from "../lib/outbox";
  import type { Voucher } from "../lib/types/followup";

  let { live = false, onNavigate }: { live?: boolean; onNavigate?: (path: string) => void } = $props();

  let items = $state<Voucher[]>([]);
  let loading = $state(true);
  let endpointMissing = $state(false);
  let loadError = $state<string | null>(null);

  const rows = $derived(toVoucherRows(items));

  async function load(signal?: AbortSignal) {
    loading = true;
    loadError = null;
    endpointMissing = false;
    try {
      items = await fetchVouchers(signal);
    } catch (e) {
      if (e instanceof ApiError && e.code === "aborted") return;
      if (isEndpointMissing(e)) {
        endpointMissing = true;
        items = [];
      } else {
        loadError = e instanceof ApiError ? e.message : "Gagal memuat Voucher.";
      }
    } finally {
      if (!signal?.aborted) loading = false;
    }
  }

  $effect(() => {
    if (!live) return;
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  });
</script>

<div class="grid grid-cols-1 gap-5">
  {#if !live}
    <Card>
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <Badge tone="info">Mode simulasi</Badge>
          <p class="mt-2 text-sm text-[var(--ss-muted)]">Masuk ke akun Operator untuk melihat Voucher Peserta.</p>
        </div>
        {#if onNavigate}
          <Button onclick={() => onNavigate("/masuk")}>Masuk sekarang</Button>
        {/if}
      </div>
    </Card>
  {:else}
    <Card>
      <p class="text-sm text-[var(--ss-muted)]">
        Voucher hanya dicatat di Seashift. Penukarannya dilakukan di luar sistem.
      </p>
      <div class="mt-4">
        {#if loading}
          <p role="status" class="text-sm text-[var(--ss-muted)]">Memuat Voucher...</p>
        {:else if loadError}
          <p role="alert" class="text-sm">{loadError}</p>
          <Button class="mt-2" variant="secondary" size="sm" onclick={() => load()}>Coba lagi</Button>
        {:else if endpointMissing}
          <p role="status" class="text-sm text-[var(--ss-muted)]">
            Voucher belum tersedia dari server. Voucher tercatat di sini saat Peserta memilih voucher.
          </p>
        {:else if rows.length === 0}
          <p class="text-sm text-[var(--ss-muted)]">Belum ada Voucher.</p>
        {:else}
          <ul class="grid">
            {#each rows as row (row.code)}
              <li class="row">
                <div class="min-w-0">
                  <p class="font-mono font-semibold">{row.code}</p>
                  <p class="mt-1 text-sm text-[var(--ss-muted)]">{row.name}</p>
                </div>
                <div class="text-right">
                  <p class="font-semibold whitespace-nowrap">{row.amountLabel}</p>
                  <p class="mt-1 text-sm whitespace-nowrap text-[var(--ss-muted)]">
                    Berlaku sampai {row.validUntilLabel}
                  </p>
                  {#if row.expired}<Badge class="mt-1 whitespace-nowrap" tone="neutral">Kedaluwarsa</Badge>{/if}
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </Card>
  {/if}
</div>

<style>
  .row {
    display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: 8px 16px;
    padding: 12px 0; border-top: 1px solid var(--ss-line);
  }
  .row:first-child { border-top: 0; padding-top: 0; }
</style>
