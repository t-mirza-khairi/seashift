<script lang="ts">
  import Badge from "../components/ui/Badge.svelte";
  import Button from "../components/ui/Button.svelte";
  import Card from "../components/ui/Card.svelte";
  import { ApiError } from "../lib/api/client";
  import { copyText } from "../lib/clipboard";
  import type { DataSource } from "../lib/api/cases";
  import { countOutbox, filterOutbox, isEndpointMissing, toOutboxRows, type OutboxAnswer, type OutboxFilter } from "../lib/outbox";
  import { loadOutbox, markSent as markMessageSent } from "../lib/outboxSource";
  import type { OutboxMessage } from "../lib/types/followup";

  let { live = false, onNavigate }: { live?: boolean; onNavigate?: (path: string) => void } = $props();

  let messages = $state<OutboxMessage[]>([]);
  let loading = $state(true);
  let source = $state<DataSource>("api");
  let loadError = $state<string | null>(null);
  let filter = $state<OutboxFilter>("pending");
  let sendingId = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let copiedId = $state<string | null>(null);
  let copyTimer: ReturnType<typeof setTimeout> | undefined;

  const rows = $derived(toOutboxRows(messages));
  const counts = $derived(countOutbox(rows));
  const visible = $derived(filterOutbox(rows, filter));

  // Filter Belum menjawab hanya muncul bila server mengirim data pilihan Peserta.
  const hasAnswers = $derived(rows.some(r => r.answer !== null));
  const FILTERS: { id: OutboxFilter; label: string }[] = [
    { id: "pending", label: "Belum terkirim" },
    { id: "unanswered", label: "Belum menjawab" },
    { id: "sent", label: "Sudah terkirim" },
    { id: "all", label: "Semua" },
  ];
  const visibleFilters = $derived(FILTERS.filter(f => f.id !== "unanswered" || hasAnswers));

  const ANSWER_TONE = { waiting: "warning", chosen: "success", default: "neutral" } as const;
  const ANSWER_GLYPH = { waiting: "pending", chosen: "done", default: "done" } as const;
  const answerTone = (a: OutboxAnswer) => ANSWER_TONE[a.state];
  const answerGlyph = (a: OutboxAnswer) => ANSWER_GLYPH[a.state];

  const EMPTY: Record<OutboxFilter, string> = {
    pending: "Semua pesan sudah terkirim.",
    unanswered: "Semua Peserta yang menerima pesan sudah menjawab.",
    sent: "Belum ada pesan yang ditandai terkirim.",
    all: "Belum ada pesan.",
  };

  async function load(signal?: AbortSignal) {
    loading = true;
    loadError = null;
    try {
      const res = await loadOutbox(undefined, signal);
      messages = res.messages;
      source = res.source;
    } catch (e) {
      if (e instanceof ApiError && e.code === "aborted") return;
      loadError = e instanceof ApiError ? e.message : "Gagal memuat Outbox.";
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

  // Cadangan bila wa.me tidak bisa dibuka, misalnya pesan dikirim dari HP lain.
  async function copyMessage(id: string, body: string) {
    actionError = null;
    if (await copyText(body)) {
      copiedId = id;
      clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copiedId = null), 2000);
    } else {
      actionError = "Pesan gagal disalin. Pilih teks pesan, lalu salin manual.";
    }
  }

  $effect(() => () => clearTimeout(copyTimer));

  // Satu permintaan per klik: tombol lain ikut terkunci sampai selesai.
  async function markSent(id: string) {
    if (sendingId) return;
    sendingId = id;
    actionError = null;
    try {
      await markMessageSent(undefined, id, source);
      await load();
    } catch (e) {
      actionError = isEndpointMissing(e)
        ? "Penandaan terkirim belum tersedia dari server."
        : e instanceof ApiError
          ? e.message
          : "Gagal menandai pesan terkirim. Coba lagi.";
    } finally {
      sendingId = null;
    }
  }
</script>

<div class="grid grid-cols-1 gap-5">
  {#if !live}
    <Card>
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <Badge tone="info">Mode simulasi</Badge>
          <p class="mt-2 text-sm text-[var(--ss-muted)]">
            Masuk ke akun Operator untuk melihat pesan Peserta yang perlu dikirim.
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
        <p class="text-sm text-[var(--ss-muted)]">
          Seashift tidak mengirim pesan otomatis. Buka WhatsApp, kirim pesannya, lalu tandai terkirim.
        </p>
        {#if !loading && !loadError}
          <Badge tone={source === "api" ? "success" : "info"}>
            {source === "api" ? "Terhubung ke API" : "Data simulasi"}
          </Badge>
        {/if}
      </div>

      <div class="mt-4 flex flex-wrap gap-2" role="group" aria-label="Saring pesan">
        {#each visibleFilters as item (item.id)}
          <Button
            size="sm"
            variant={filter === item.id ? "primary" : "secondary"}
            aria-pressed={filter === item.id}
            onclick={() => (filter = item.id)}
          >
            {item.label} ({counts[item.id]})
          </Button>
        {/each}
      </div>

      <p class="sr-only" role="status" aria-live="polite">{copiedId ? "Pesan tersalin." : ""}</p>

      {#if actionError}
        <p class="mt-3 text-sm text-[var(--ss-danger)]" role="alert">{actionError}</p>
      {/if}

      {#if loading}
        <p role="status" class="mt-4 text-sm text-[var(--ss-muted)]">Memuat Outbox...</p>
      {:else if loadError}
        <div class="mt-4">
          <p role="alert" class="text-sm">{loadError}</p>
          <Button class="mt-2" variant="secondary" size="sm" onclick={() => load()}>Coba lagi</Button>
        </div>
      {:else if rows.length === 0}
        <p class="mt-4 text-sm text-[var(--ss-muted)]">
          Belum ada pesan. Pesan untuk Peserta muncul setelah Owner menyetujui Kasus.
        </p>
      {:else if visible.length === 0}
        <p class="mt-4 text-sm text-[var(--ss-muted)]">
          {EMPTY[filter]}
        </p>
      {:else}
        <ul class="mt-4 grid gap-3">
          {#each visible as row (row.id)}
            <li class={["message", { sent: row.sent }]}>
              <div class="flex flex-wrap items-center justify-between gap-2">
                <p class="font-semibold">{row.name}</p>
                <!-- Satu kapsul status per pesan: status kirim sebelum terkirim, jawaban Peserta sesudahnya. -->
                <div class="flex flex-wrap items-center gap-2">
                  <Badge tone="neutral">{row.kindLabel}</Badge>
                  {#if row.sent && row.answer}
                    <Badge tone="neutral">{row.sentLabel}</Badge>
                    <Badge tone={answerTone(row.answer)} glyph={answerGlyph(row.answer)}>{row.answer.label}</Badge>
                  {:else}
                    <Badge tone={row.sent ? "success" : "warning"}>{row.sentLabel}</Badge>
                  {/if}
                </div>
              </div>
              {#if row.sent && row.answer?.detail}
                <p class="answer-detail">{row.answer.detail}</p>
              {/if}
              <p class="body">{row.body}</p>
              <div class="mt-3 flex flex-wrap gap-2">
                {#if row.waUrl}
                  <a class="wa-link" href={row.waUrl} target="_blank" rel="noopener noreferrer">
                    Buka WhatsApp
                  </a>
                {:else}
                  <span class="text-sm text-[var(--ss-muted)]">Tautan WhatsApp tidak valid.</span>
                {/if}
                <Button size="sm" variant="secondary" onclick={() => copyMessage(row.id, row.body)}>
                  {copiedId === row.id ? "Tersalin" : "Salin pesan"}
                </Button>
                {#if !row.sent}
                  <Button
                    size="sm"
                    variant="secondary"
                    loading={sendingId === row.id}
                    disabled={sendingId !== null}
                    onclick={() => markSent(row.id)}
                  >
                    Tandai terkirim
                  </Button>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </Card>
  {/if}
</div>

<style>
  .message {
    padding: 1rem;
    border: 1px solid var(--ss-line);
    border-radius: var(--ss-radius-control, 12px);
    background: var(--ss-surface);
  }
  .message.sent {
    background: transparent;
  }
  .answer-detail {
    margin-top: 0.25rem;
    color: var(--ss-muted);
    font-size: 0.75rem;
    text-align: right;
  }
  .body {
    margin-top: 0.5rem;
    font-size: 0.875rem;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .wa-link {
    display: inline-flex;
    align-items: center;
    min-height: 34px;
    padding: 0.375rem 0.75rem;
    border-radius: var(--ss-radius-control, 12px);
    background: var(--ss-ocean);
    color: var(--ss-surface);
    font-size: 0.75rem;
    font-weight: 600;
  }
  .wa-link:hover {
    background: #105860;
  }
  .wa-link:focus-visible {
    outline: 2px solid var(--ss-ocean);
    outline-offset: 2px;
  }
</style>
