<script lang="ts">
  import Icon from "../icons/DashboardIcon.svelte";
  import Card from "../ui/Card.svelte";
  import Badge from "../ui/Badge.svelte";
  import { caseStatusGlyph } from "../../lib/caseLabels";
  import type { CaseSummary } from "../../lib/types/dashboard";
  let { cases, onSelect, onAll }: {
    cases: CaseSummary[];
    onSelect: (item: CaseSummary) => void;
    onAll: () => void;
  } = $props();
</script>

<Card class="flex flex-col gap-2 p-[13px]">
  <div class="overview-heading">
    <h2>Kasus terbaru</h2>
    <button onclick={onAll}>Lihat semua <Icon name="arrow-up-right" size={16} /></button>
  </div>
  {#each cases.slice(0,3) as item (item.id)}
    <button class="case" onclick={() => onSelect(item)}>
      <span class="symbol" data-icon={item.icon}><Icon name={item.icon} size={21} /></span>
      <span class="title">{item.title}
        <small>{item.id} · {item.tripCount} Trip · {item.dateLabel}</small>
      </span>
      {#if item.status === "needs_manual_handling"}
        <Badge tone="danger">Perlu Penanganan Manual</Badge>
      {:else}
        <Badge tone={item.statusTone} glyph={caseStatusGlyph(item.status)}>{item.statusLabel}</Badge>
      {/if}
      <span class="more"><Icon name="chevron-right" size={16} /></span>
    </button>
  {:else}
    <p class="overview-empty">Belum ada kasus.</p>
  {/each}
</Card>

<style>
  .overview-heading { padding: 2px 8px 6px; }
  .case {
    flex: 1; display: flex; align-items: center; gap: 12px; cursor: pointer;
    background: linear-gradient(110deg,#fff,#f9fbfa); border: 1px solid #e7eeec;
    border-radius: 15px; padding: 12px 13px; text-align: left;
    box-shadow: 0 2px 4px #123b4a06; font-size: 13px;
  }
  .case:hover { background: #f3faf7; border-color: #a4cbc5; }
  .title { flex: 1; font-weight: 600; }
  small { display: block; margin-top: 3px; color: var(--ss-muted); font-size: 12px; font-weight: 400; }
  .symbol {
    width: 39px; height: 39px; border-radius: 12px; flex: none; display: grid; place-items: center;
    background: #e4f2ee; color: var(--ss-ocean); box-shadow: inset 0 0 0 1px #123b4a06,0 2px 3px #123b4a08;
  }
  .symbol[data-icon="storm"] { color: #b73f42; background: #ffe9e6; }
  .symbol[data-icon="document"] { color: var(--ss-info); background: #e4f3f6; }
  .more { color: var(--ss-muted); }
  @container (max-width: 935px) {
    .case { display: grid; grid-template-columns: auto 1fr; gap: 6px 10px; justify-items: start; }
    .symbol { grid-row: 1 / 3; align-self: start; }
    .more { display: none; }
  }
  @container (max-width: 390px) {
    .case { padding: 10px; }
    .symbol { width: 30px; height: 30px; }
    .overview-heading { padding-inline: 0; }
  }
</style>
