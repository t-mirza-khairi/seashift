<script lang="ts">
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import Card from "../ui/Card.svelte";
  import { subscribeCaseEvents, type CaseEventsConnection } from "../../lib/api/caseEvents";
  import { applyStep, groupTraceRuns, isDraftSavedStep, toolLabel } from "../../lib/caseTrace";
  import { caseStatusGlyph, caseStatusLabel, caseStatusTone } from "../../lib/caseLabels";
  import { formatWib } from "../../lib/format";
  import type { CaseStatus, CaseStatusEvent, TraceStep } from "../../lib/types/cases";

  let {
    caseId,
    onChange,
    onSteps,
  }: {
    caseId: string;
    onChange?: (status?: CaseStatus) => void;
    onSteps?: (steps: TraceStep[]) => void;
  } = $props();

  let rows = $state<TraceStep[]>([]);
  let connection = $state<CaseEventsConnection>("connecting");
  let status = $state<CaseStatusEvent | null>(null);
  let attempt = $state(0);
  let liveAnnouncement = $state("");

  const runs = $derived(groupTraceRuns(rows));
  const latestRun = $derived(runs.at(-1) ?? null);
  const olderRuns = $derived(runs.slice(0, -1).reverse());

  const CONNECTION: Record<CaseEventsConnection, { label: string; tone: "neutral" | "success" | "warning" | "danger" }> = {
    connecting: { label: "Menyambung…", tone: "neutral" },
    open: { label: "Tersambung", tone: "success" },
    reconnecting: { label: "Menyambung ulang…", tone: "warning" },
    closed: { label: "Terputus", tone: "danger" },
  };

  $effect(() => {
    const id = caseId;
    void attempt;
    rows = [];
    status = null;
    onSteps?.([]);
    liveAnnouncement = "";

    // Tunggu putaran ulang riwayat SSE selesai sebelum mengumumkan langkah baru.
    let liveReady = false;
    let settleTimer: ReturnType<typeof setTimeout> | undefined;
    const armLive = () => {
      clearTimeout(settleTimer);
      settleTimer = setTimeout(() => {
        liveReady = true;
      }, 500);
    };

    // Koneksi ditutup saat komponen dilepas atau pindah Kasus.
    const close = subscribeCaseEvents(id, {
      onStep: step => {
        const next = applyStep(rows, step);
        const isAdded = next.length > rows.length;
        const isNewest = isAdded && next[next.length - 1].seq === step.seq;
        rows = next;
        onSteps?.(rows);
        if (!liveReady) {
          armLive();
          return;
        }
        if (isAdded && isDraftSavedStep(step)) onChange?.();
        if (isNewest) {
          const summary = step.result_summary.trim();
          liveAnnouncement = summary ? `${toolLabel(step.tool)}: ${summary}` : toolLabel(step.tool);
        }
      },
      onStatus: event => {
        status = event;
        onChange?.(event.status);
      },
      onConnection: state => {
        connection = state;
        // Server tidak mengulang event status yang terlewat sebelum koneksi terbuka.
        if (state === "open") {
          if (!liveReady) armLive();
          onChange?.();
        }
      },
    });

    return () => {
      clearTimeout(settleTimer);
      close();
    };
  });
</script>

{#snippet traceStep(row: TraceStep)}
  <li class="step">
    <p class="text-xs text-[var(--ss-muted)]">{formatWib(row.at)}</p>
    <p class="font-semibold">{toolLabel(row.tool)}</p>
    <p>{row.result_summary}</p>
    {#if row.reason}<p class="text-sm text-[var(--ss-muted)]">{row.reason}</p>{/if}
    {#if row.args_summary}
      <details class="mt-1 text-sm">
        <summary class="detail-toggle">
          Detail<span class="sr-only"> {toolLabel(row.tool)} (langkah {row.seq})</span>
        </summary>
        <p class="wrap-anywhere">{row.args_summary}</p>
      </details>
    {/if}
  </li>
{/snippet}

<Card>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h2 class="font-semibold">Aktivitas agen</h2>
    <Badge tone={CONNECTION[connection].tone} aria-live="polite">{CONNECTION[connection].label}</Badge>
  </div>

  <p class="sr-only" aria-live="polite" aria-atomic="true">{liveAnnouncement}</p>

  {#if status}
    {#if status.status === "needs_manual_handling"}
      <div role="alert" class="manual mt-3">
        <strong>Perlu Penanganan Manual</strong>
        <p>{status.reason || "Agen tidak dapat menyelesaikan Kasus ini."} Kasus diserahkan sepenuhnya kepada tim Operator.</p>
      </div>
    {:else}
      <p class="mt-3 text-sm" role="status">
        Status Kasus: <Badge tone={caseStatusTone(status.status)} glyph={caseStatusGlyph(status.status)}>{caseStatusLabel(status.status)}</Badge>
      </p>
    {/if}
  {/if}

  {#if connection === "closed"}
    <div class="mt-3" role="alert">
      <p>Aktivitas agen tidak dapat dimuat. Sesi mungkin berakhir atau Kasus tidak tersedia.</p>
      <Button class="mt-2" variant="secondary" size="sm" onclick={() => attempt++}>Sambungkan ulang</Button>
    </div>
  {/if}

  {#if latestRun}
    {#if runs.length > 1}
      <p class="mt-3 text-xs font-semibold text-[var(--ss-muted)]">
        Putaran terbaru (#{latestRun.runNumber}) · {formatWib(latestRun.startedAt)} · {latestRun.steps.length} langkah
      </p>
    {/if}

    <ol class="mt-3 grid gap-3">
      {#each latestRun.steps as row (row.seq)}
        {@render traceStep(row)}
      {/each}
    </ol>
  {/if}

  {#if olderRuns.length > 0}
    <div class="mt-4 grid gap-2 border-t border-[var(--ss-line)] pt-3">
      <p class="text-xs font-semibold text-[var(--ss-muted)]">Putaran sebelumnya ({olderRuns.length})</p>
      {#each olderRuns as run (run.firstSeq)}
        <details class="run-group">
          <summary class="run-summary">
            <span class="run-time">{formatWib(run.startedAt)}</span>
            <span class="run-text">Putaran #{run.runNumber} ({run.steps.length} langkah) — {run.summary}</span>
          </summary>
          <ol class="mt-2 grid gap-3 pb-2 pl-4">
            {#each run.steps as row (row.seq)}
              {@render traceStep(row)}
            {/each}
          </ol>
        </details>
      {/each}
    </div>
  {/if}

  {#if rows.length === 0 && connection !== "closed"}
    <p class="mt-3 text-sm text-[var(--ss-muted)]">Menunggu langkah agen…</p>
  {/if}
</Card>

<style>
  .step {
    padding-left: 12px;
    border-left: 2px solid var(--ss-line);
  }
  .detail-toggle,
  .run-summary {
    align-items: center;
    min-height: 44px;
    cursor: pointer;
    list-style: none;
  }
  .detail-toggle::-webkit-details-marker,
  .run-summary::-webkit-details-marker {
    display: none;
  }
  .detail-toggle::before,
  .run-summary::before {
    content: "▸" / "";
    flex-shrink: 0;
    color: var(--ss-ocean);
  }
  details[open] > .detail-toggle::before,
  .run-group[open] > .run-summary::before {
    content: "▾" / "";
  }
  .detail-toggle {
    display: inline-flex;
    gap: 6px;
    padding: 0 4px;
    color: var(--ss-ocean);
  }
  .run-group {
    border: 1px solid var(--ss-line);
    border-radius: 10px;
    padding: 0 12px;
  }
  .run-summary {
    display: flex;
    gap: 8px;
    padding: 4px 0;
  }
  .run-time {
    flex-shrink: 0;
    font-size: 0.75rem;
    color: var(--ss-muted);
  }
  .run-text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.875rem;
  }
  .manual {
    padding: 14px 16px;
    border: 1px solid var(--ss-danger);
    border-radius: 12px;
    background: #fdecec;
  }
</style>
