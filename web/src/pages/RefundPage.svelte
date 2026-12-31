<script lang="ts">
  import Badge from "../components/ui/Badge.svelte";
  import Button from "../components/ui/Button.svelte";
  import Card from "../components/ui/Card.svelte";
  import type { UserRole } from "../lib/api/auth";
  import { ApiError } from "../lib/api/client";
  import { fetchRefundObligations, markRefundPaid } from "../lib/api/finance";
  import { canMarkPaid, refundSummary, toRefundRows, type RefundRow } from "../lib/finance";
  import { isEndpointMissing } from "../lib/outbox";
  import type { RefundObligation } from "../lib/types/followup";

  let {
    live = false,
    role,
    onNavigate,
  }: { live?: boolean; role: UserRole; onNavigate?: (path: string) => void } = $props();

  let items = $state<RefundObligation[]>([]);
  let loading = $state(true);
  let endpointMissing = $state(false);
  let loadError = $state<string | null>(null);

  let dialog = $state<HTMLDialogElement>();
  let target = $state<RefundRow | null>(null);
  let pending = $state(false);
  let dialogError = $state<string | null>(null);

  const rows = $derived(toRefundRows(items));
  const summary = $derived(refundSummary(rows));
  const owner = $derived(live && canMarkPaid(role));

  $effect(() => {
    if (!owner && dialog?.open) {
      dialog.close();
      target = null;
      dialogError = null;
    }
  });

  async function load(signal?: AbortSignal) {
    loading = true;
    loadError = null;
    endpointMissing = false;
    try {
      items = await fetchRefundObligations(signal);
    } catch (e) {
      if (e instanceof ApiError && e.code === "aborted") return;
      if (isEndpointMissing(e)) {
        endpointMissing = true;
        items = [];
      } else {
        loadError = e instanceof ApiError ? e.message : "Gagal memuat Kewajiban Refund.";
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

  function ask(row: RefundRow) {
    if (!owner || row.paid) return;
    target = row;
    dialogError = null;
    dialog?.showModal();
  }

  // Tombol konfirmasi terkunci selama request berjalan, jadi klik ganda hanya mengirim satu POST.
  async function confirmPaid() {
    if (!owner || !target || pending) return;
    pending = true;
    dialogError = null;
    try {
      await markRefundPaid(target.id);
      dialog?.close();
      await load();
    } catch (e) {
      dialogError =
        e instanceof ApiError && e.status === 403
          ? "Hanya Owner yang dapat menandai refund lunas."
          : e instanceof ApiError
            ? e.message
            : "Gagal menandai lunas. Coba lagi.";
    } finally {
      pending = false;
    }
  }

  function cancel(event: Event) {
    if (pending) event.preventDefault();
  }
</script>

<div class="grid grid-cols-1 gap-5">
  {#if !live}
    <Card>
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <Badge tone="info">Mode simulasi</Badge>
          <p class="mt-2 text-sm text-[var(--ss-muted)]">
            Masuk ke akun Operator untuk melihat Kewajiban Refund Peserta.
          </p>
        </div>
        {#if onNavigate}
          <Button onclick={() => onNavigate("/masuk")}>Masuk sekarang</Button>
        {/if}
      </div>
    </Card>
  {:else}
    <Card>
      <div class="flex flex-wrap items-start justify-between gap-3">
        <div>
          <p class="text-sm text-[var(--ss-muted)]">Total belum lunas</p>
          <p class="mt-1 text-2xl font-bold">{loading || endpointMissing ? "—" : summary.unpaidTotalLabel}</p>
          {#if !loading && !endpointMissing && !loadError}
            <p class="mt-1 text-sm text-[var(--ss-muted)]">{summary.unpaidCount} Peserta menunggu transfer</p>
          {/if}
        </div>
        {#if !owner}
          <Badge tone="neutral">Hanya lihat</Badge>
        {/if}
      </div>
      <p class="mt-3 text-sm text-[var(--ss-muted)]">
        Transfer refund dilakukan di luar Seashift.
        {owner ? "Setelah transfer, tandai lunas di sini." : "Hanya Owner yang dapat menandai lunas."}
      </p>
    </Card>

    <Card>
      {#if loading}
        <p role="status" class="text-sm text-[var(--ss-muted)]">Memuat Kewajiban Refund...</p>
      {:else if loadError}
        <p role="alert" class="text-sm">{loadError}</p>
        <Button class="mt-2" variant="secondary" size="sm" onclick={() => load()}>Coba lagi</Button>
      {:else if endpointMissing}
        <p role="status" class="text-sm text-[var(--ss-muted)]">
          Kewajiban Refund belum tersedia dari server. Refund tercatat di sini saat Peserta memilih refund.
        </p>
      {:else if rows.length === 0}
        <p class="text-sm text-[var(--ss-muted)]">Belum ada Kewajiban Refund.</p>
      {:else}
        <ul class="grid">
          {#each rows as row (row.id)}
            <li class="row">
              <div class="min-w-0">
                <p class="font-semibold">{row.name}</p>
                <p class="mt-1 text-sm whitespace-nowrap">{row.amountLabel}</p>
              </div>
              <div class="flex flex-wrap items-center justify-end gap-2">
                <Badge class="whitespace-nowrap" tone={row.paid ? "success" : "warning"}>{row.paidLabel}</Badge>
                {#if owner && !row.paid}
                  <Button size="sm" variant="secondary" onclick={() => ask(row)}>Tandai lunas</Button>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </Card>
  {/if}
</div>

<dialog bind:this={dialog} aria-labelledby="paid-title" aria-describedby="paid-note"
  closedby={pending ? "none" : "any"} oncancel={cancel} onclose={() => (target = null)}>
  {#if target}
    <h2 id="paid-title">Tandai refund lunas?</h2>
    <p id="paid-note" class="note">
      Refund <strong>{target.amountLabel}</strong> untuk <strong>{target.name}</strong> akan dicatat lunas.
      Pastikan transfer sudah Anda lakukan. Status lunas tidak dapat dibatalkan dari Seashift.
    </p>
    {#if dialogError}<p class="error" role="alert">{dialogError}</p>{/if}
    <footer>
      <Button variant="secondary" disabled={pending} onclick={() => dialog?.close()}>Batal</Button>
      <Button loading={pending} onclick={confirmPaid}>Tandai lunas</Button>
    </footer>
  {/if}
</dialog>

<style>
  dialog {
    margin: auto; width: min(440px, calc(100vw - 24px));
    padding: 22px; border: 0; border-radius: var(--ss-radius-card);
    background: var(--ss-surface); color: var(--ss-coastal); box-shadow: 0 24px 60px #123b4a40;
  }
  dialog::backdrop { background: #123b4a77; }
  .row {
    display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px;
    padding: 12px 0; border-top: 1px solid var(--ss-line);
  }
  .row:first-child { border-top: 0; padding-top: 0; }
  h2 { font-size: 18px; font-weight: 700; }
  .note { margin-top: 8px; font-size: 14px; color: var(--ss-muted); }
  .note strong { color: var(--ss-coastal); }
  .error { margin-top: 12px; padding: 10px 12px; border-radius: 12px; background: #fbe9e9; color: #8f2f2f; font-size: 13px; }
  footer { margin-top: 16px; display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
  @media (max-width: 480px) {
    dialog { padding: 16px; }
    footer :global(button) { flex: 1 1 100%; }
  }
</style>
