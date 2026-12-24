<script lang="ts">
  import Badge from "../ui/Badge.svelte";
  import Button from "../ui/Button.svelte";
  import Card from "../ui/Card.svelte";
  import { subscribeCaseEvents, type CaseEventsConnection } from "../../lib/api/caseEvents";
  import { applyStep, toolLabel } from "../../lib/caseTrace";
  import { caseStatusLabel, caseStatusTone } from "../../lib/caseLabels";
  import { formatWib } from "../../lib/format";
  import { demoTrace } from "../../lib/mocks/cases";
  import type { CaseStatusEvent, TraceStep } from "../../lib/types/cases";

  let { caseId, mode }: { caseId: string; mode: "live" | "demo" } = $props();

  let rows = $state<TraceStep[]>([]);
  let connection = $state<CaseEventsConnection>("connecting");
  let status = $state<CaseStatusEvent | null>(null);
  let attempt = $state(0);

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

    if (mode === "demo") {
      // Putar ulang langkah contoh satu per detik.
      const steps = demoTrace[id] ?? [];
      let next = 0;
      const timer = setInterval(() => {
        if (next >= steps.length) return clearInterval(timer);
        rows = applyStep(rows, steps[next++]);
      }, 1000);
      return () => clearInterval(timer);
    }

    // Koneksi ditutup saat komponen dilepas atau pindah Kasus.
    return subscribeCaseEvents(id, {
      onStep: step => (rows = applyStep(rows, step)),
      onStatus: event => (status = event),
      onConnection: state => (connection = state),
    });
  });

  const replayDone = $derived(mode === "demo" && rows.length === (demoTrace[caseId]?.length ?? 0));
</script>

<Card>
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h2 class="font-semibold">Aktivitas agen</h2>
    {#if mode === "live"}
      <Badge tone={CONNECTION[connection].tone} aria-live="polite">{CONNECTION[connection].label}</Badge>
    {:else}
      <Badge tone="info">Simulasi</Badge>
    {/if}
  </div>

  {#if status}
    {#if status.status === "needs_manual_handling"}
      <div role="alert" class="manual mt-3">
        <strong>Perlu Penanganan Manual</strong>
        <p>{status.reason || "Agen tidak dapat menyelesaikan Kasus ini."} Kasus diserahkan sepenuhnya kepada tim Operator.</p>
      </div>
    {:else}
      <p class="mt-3 text-sm" role="status">
        Status Kasus: <Badge tone={caseStatusTone(status.status)}>{caseStatusLabel(status.status)}</Badge>
      </p>
    {/if}
  {/if}

  {#if mode === "live" && connection === "closed"}
    <div class="mt-3" role="alert">
      <p>Aktivitas agen tidak dapat dimuat. Sesi mungkin berakhir atau Kasus tidak tersedia.</p>
      <Button class="mt-2" variant="secondary" size="sm" onclick={() => attempt++}>Sambungkan ulang</Button>
    </div>
  {/if}

  <ol class="mt-3 grid gap-3" aria-live="polite">
    {#each rows as row (row.seq)}
      <li class="step">
        <p class="text-xs text-[var(--ss-muted)]">{formatWib(row.at)}</p>
        <p class="font-semibold">{toolLabel(row.tool)}</p>
        <p>{row.result_summary}</p>
        {#if row.reason}<p class="text-sm text-[var(--ss-muted)]">{row.reason}</p>{/if}
        {#if row.args_summary}
          <details class="mt-1 text-sm">
            <summary>Detail</summary>
            <p class="wrap-anywhere">{row.args_summary}</p>
          </details>
        {/if}
      </li>
    {/each}
  </ol>

  {#if rows.length === 0 && connection !== "closed"}
    <p class="text-sm text-[var(--ss-muted)]">
      {mode === "demo" && replayDone ? "Tidak ada langkah agen dalam data simulasi ini." : "Menunggu langkah agen…"}
    </p>
  {/if}
</Card>

<style>
  .step {
    padding-left: 12px;
    border-left: 2px solid var(--ss-line);
  }
  summary {
    cursor: pointer;
    color: var(--ss-ocean);
  }
  .manual {
    padding: 14px 16px;
    border: 1px solid var(--ss-danger);
    border-radius: 12px;
    background: #fdecec;
  }
</style>
