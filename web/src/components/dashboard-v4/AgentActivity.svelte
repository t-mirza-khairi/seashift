<script lang="ts">
  import Icon from "../icons/DashboardIcon.svelte";
  import Card from "../ui/Card.svelte";
  import type { ActivityState, TraceRow } from "../../lib/types/dashboard";

  let { activities, state = "ready", onHistory }: {
    activities: TraceRow[];
    state?: ActivityState;
    onHistory?: () => void;
  } = $props();

  const EMPTY: Record<ActivityState, string> = {
    loading: "Memuat aktivitas agen…",
    ready: "Belum ada aktivitas agen.",
    error: "Aktivitas agen gagal dimuat.",
  };
  const clock = new Intl.DateTimeFormat("id-ID", { hour: "2-digit", minute: "2-digit", timeZone: "Asia/Jakarta" });
</script>

<Card variant="agent" class="flex flex-col gap-4">
  <div class="overview-heading">
    <h2><span class="icon"><Icon name="agent" size={18} /></span>Aktivitas AI</h2>
    {#if onHistory}
      <button onclick={onHistory}><Icon name="clock" size={15} />Riwayat</button>
    {/if}
  </div>
  <ol aria-label="Aktivitas agen">
    {#each (onHistory ? activities.slice(-3) : activities) as activity (activity.case_id + "/" + activity.seq)}
      <li>
        <span class={["check", { failed: activity.failed }]}>
          <Icon name={activity.failed ? "close" : "check"} size={15} />
        </span>
        <div>
          <strong>{activity.title}{#if activity.failed}<span class="sr-only"> (gagal)</span>{/if}</strong>
          <p>{activity.result_summary}</p>
        </div>
        <time datetime={activity.at}>{clock.format(new Date(activity.at))}</time>
      </li>
    {:else}
      <li class="overview-empty">{EMPTY[state]}</li>
    {/each}
  </ol>
</Card>

<style>
  .icon, .check { display: grid; place-items: center; flex: none; }
  .icon {
    width: 30px; height: 30px; color: white; border-radius: 10px;
    background: linear-gradient(145deg,#48a9a6,#176b73); box-shadow: 0 4px 9px -3px #176b7366;
  }
  ol { display: flex; flex: 1; flex-direction: column; }
  li { display: flex; flex: 1; gap: 13px; position: relative; font-size: 13px; }
  li:not(:last-child) { padding-bottom: 16px; }
  li:not(:last-child)::before { content: ""; position: absolute; top: 26px; bottom: 0; left: 12px; border-left: 2px dashed #beded5; }
  .check {
    width: 26px; height: 26px; border-radius: 50%; color: #217550;
    background: #d9f2e6; box-shadow: inset 0 0 0 1px #27845a1c,0 2px 5px #27845a14;
  }
  .check.failed { color: #a63737; background: #ffeded; box-shadow: inset 0 0 0 1px #a637371c; }
  strong { font-weight: 600; }
  p, time { font-size: 12px; color: var(--ss-muted); margin-top: 2px; }
  time { margin-left: auto; font-variant-numeric: tabular-nums; }
  @container (max-width: 400px) { li { gap: 9px; } }
</style>
