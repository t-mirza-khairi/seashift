<script lang="ts">
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import Card from "../ui/Card.svelte";
  import { ApiError } from "../../lib/api/client";
  import { getCaseOutcome, type CaseOutcome } from "../../lib/api/caseOutcome";
  import { describeMoneyDifference, formatDecisionDuration, outcomeErrorMessage } from "../../lib/caseOutcome";
  import { formatRupiah } from "../../lib/format";

  // Kartu mengambil datanya sendiri, jadi gagal memuat tidak menghalangi bagian lain Detail Kasus.
  let { caseId }: { caseId: string } = $props();

  let outcome = $state<CaseOutcome | null>(null);
  let status = $state<"loading" | "ready" | "error">("loading");
  let error = $state("");
  let retryable = $state(true);

  const difference = $derived(
    outcome ? describeMoneyDifference(outcome.money.actual_out, outcome.money.simulated_mixed_out) : null,
  );
  const answerRows = $derived(
    outcome
      ? [
          { label: "Ikut", value: outcome.answers.join },
          { label: "Voucher", value: outcome.answers.voucher },
          { label: "Refund", value: outcome.answers.refund },
          { label: "Belum menjawab", value: outcome.answers.pending },
        ]
      : [],
  );

  async function load(signal?: AbortSignal) {
    status = "loading";
    try {
      const next = await getCaseOutcome(caseId, signal);
      outcome = next;
      status = "ready";
    } catch (e) {
      if (e instanceof ApiError && e.code === "aborted") return;
      outcome = null;
      error = outcomeErrorMessage(e);
      // Endpoint belum ada atau Kasus bukan milik Operator: mencoba lagi tidak akan membantu.
      retryable = !(e instanceof ApiError && [404, 405, 409, 501].includes(e.status));
      status = "error";
    }
  }

  $effect(() => {
    void caseId;
    const controller = new AbortController();
    load(controller.signal);
    return () => controller.abort();
  });
</script>

<Card>
  <section class="outcome" aria-labelledby="outcome-title">
    <div class="head">
      <h2 id="outcome-title">Hasil Kasus</h2>
      {#if outcome?.provisional}<Badge tone="warning">Sementara</Badge>{/if}
    </div>

    {#if status === "loading"}
      <p role="status" class="muted">Memuat hasil Kasus…</p>
    {:else if status === "error" || !outcome}
      <p role="status" class="muted">{error}</p>
      {#if retryable}
        <Button class="mt-2" variant="secondary" size="sm" onclick={() => load()}>Coba lagi</Button>
      {/if}
    {:else}
      {#if outcome.provisional}
        <p class="note">
          Masih ada {outcome.answers.pending} Peserta yang belum menjawab. Angka di bawah bisa berubah sampai Tenggat Jawaban.
        </p>
      {/if}

      <div class="grid">
        <div class="block">
          <h3>Jawaban Peserta</h3>
          <dl class="counts">
            {#each answerRows as row (row.label)}
              <div><dt>{row.label}</dt><dd>{row.value}</dd></div>
            {/each}
          </dl>
          {#if outcome.answers.defaulted > 0}
            <p class="muted small">{outcome.answers.defaulted} jawaban terisi otomatis dari Pilihan Bawaan.</p>
          {/if}
        </div>

        <div class="block">
          <h3>Uang keluar</h3>
          <dl class="pairs">
            <div><dt>Nyata</dt><dd>{formatRupiah(outcome.money.actual_out)}</dd></div>
            <div><dt>Perkiraan campuran</dt><dd>{formatRupiah(outcome.money.simulated_mixed_out)}</dd></div>
          </dl>
          {#if difference}<p class="muted small">{difference.text}.</p>{/if}
        </div>

        <div class="block">
          <h3>Refund dan Voucher</h3>
          <dl class="pairs">
            <div>
              <dt>Refund lunas</dt>
              <dd>{formatRupiah(outcome.refund.paid)} <span class="muted">dari {formatRupiah(outcome.refund.total)}</span></dd>
            </div>
            <div><dt>Nilai Voucher</dt><dd>{formatRupiah(outcome.voucher_total)}</dd></div>
          </dl>
          <p class="muted small">Voucher tidak dihitung sebagai uang keluar.</p>
        </div>

        <div class="block">
          <h3>Waktu keputusan</h3>
          <p class="big">{formatDecisionDuration(outcome.opened_at, outcome.approved_at)}</p>
          <p class="muted small">Dari Kasus dibuka sampai disetujui Owner.</p>
        </div>
      </div>
    {/if}
  </section>
</Card>

<style>
  .outcome {
    display: grid;
    gap: 12px;
    min-width: 0;
  }
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  h2 {
    font-size: 1rem;
    font-weight: 700;
    color: var(--ss-coastal);
  }
  h3 {
    font-size: 0.8125rem;
    font-weight: 600;
    color: var(--ss-muted);
  }
  .muted {
    color: var(--ss-muted);
    font-size: 0.875rem;
  }
  .small {
    font-size: 0.8125rem;
    line-height: 1.5;
  }
  .note {
    padding: 10px 12px;
    border: 1px solid #f5dfa6;
    border-radius: var(--ss-radius-control);
    background: #fffbeb;
    color: #92400e;
    font-size: 0.8125rem;
    line-height: 1.5;
  }
  .grid {
    display: grid;
    gap: 12px;
  }
  @media (min-width: 640px) {
    .grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .block {
    display: grid;
    align-content: start;
    gap: 8px;
    min-width: 0;
    padding: 14px;
    border: 1px solid var(--ss-line);
    border-radius: var(--ss-radius-control);
  }
  .counts {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 6px;
  }
  /* Angka rata bawah, supaya tetap sejajar walau label "Belum menjawab" turun dua baris. */
  .counts div {
    display: grid;
    grid-template-rows: 1fr auto;
    gap: 2px;
  }
  .counts dt {
    font-size: 0.75rem;
    color: var(--ss-muted);
  }
  .counts dd {
    font-size: 1.25rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .pairs {
    display: grid;
    gap: 6px;
  }
  .pairs div {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 12px;
  }
  .pairs dt {
    font-size: 0.875rem;
    color: var(--ss-muted);
  }
  .pairs dd {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .big {
    font-size: 1.25rem;
    font-weight: 700;
  }
  @media (max-width: 420px) {
    .counts {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
