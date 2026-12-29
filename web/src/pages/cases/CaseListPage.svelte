<script lang="ts">
  import DashboardIcon from "../../components/icons/DashboardIcon.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Card from "../../components/ui/Card.svelte";
  import { caseCode, caseStatusGlyph, caseStatusLabel, caseStatusTone, summarizeCaseTrips, triggerKindLabel } from "../../lib/caseLabels";
  import { formatWib } from "../../lib/format";
  import { listCases, type CaseSummary as ApiCaseSummary } from "../../lib/api/cases";
  import { ApiError } from "../../lib/api/client";
  import { follow, routes } from "../../lib/config/navigation";
  import type { CaseSummary as DashboardCaseSummary } from "../../lib/types/dashboard";

  let {
    filter = "all",
    extraCases = [],
    onNavigate,
  }: {
    /** approval: hanya Kasus yang menunggu tindakan Owner. */
    filter?: "all" | "approval";
    extraCases?: DashboardCaseSummary[];
    onNavigate: (path: string) => void;
  } = $props();

  let loading = $state(true);
  let apiItems = $state<ApiCaseSummary[]>([]);
  let error = $state<string | null>(null);
  let reloadCount = $state(0);

  $effect(() => {
    void reloadCount;
    const controller = new AbortController();
    loading = true;
    error = null;
    listCases(controller.signal)
      .then((res) => {
        apiItems = res.data;
      })
      .catch((e) => {
        if (e instanceof ApiError && e.code === "aborted") return;
        if (e instanceof ApiError && (e.status === 404 || e.status === 405 || e.status === 501)) {
          apiItems = [];
        } else {
          error = e instanceof ApiError ? e.message : "Gagal memuat daftar Kasus.";
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) loading = false;
      });
    return () => controller.abort();
  });

  const rows = $derived([
    ...apiItems
      .filter(
        (item) =>
          filter === "all" ||
          item.status === "submitted" ||
          item.status === "needs_manual_handling",
      )
      .map((item) => ({
        id: item.id,
        tripSummary: summarizeCaseTrips(item.trip_names, item.trip_count),
        nextDepartureLabel: item.next_departure_at ? formatWib(item.next_departure_at) : null,
        triggerLabel: triggerKindLabel(item.trigger_kind),
        lastTriggerLabel: formatWib(item.last_trigger_at ?? item.created_at),
        status: item.status,
      })),
    ...extraCases
      .filter(
        (item) =>
          !apiItems.some((api) => api.id === item.id) &&
          (filter === "all" ||
            item.status === "submitted" ||
            item.status === "needs_manual_handling"),
      )
      .map((item) => ({
        id: item.id,
        tripSummary: summarizeCaseTrips(item.tripNames, item.tripCount),
        nextDepartureLabel: item.nextDepartureLabel ?? null,
        triggerLabel: item.title,
        lastTriggerLabel: item.lastTriggerLabel ?? item.dateLabel,
        status: item.status,
      })),
  ]);
</script>

{#if loading}
  <Card><p role="status">Memuat daftar Kasus…</p></Card>
{:else if error}
  <Card>
    <p role="alert">{error}</p>
    <Button variant="secondary" size="sm" class="mt-3" onclick={() => (reloadCount += 1)}>
      Coba lagi
    </Button>
  </Card>
{:else if rows.length > 0}
  <Card class="!p-0 overflow-hidden divide-y divide-[var(--ss-line)]">
    {#each rows as item (item.id)}
      <a
        class="group flex min-h-[44px] flex-wrap items-center justify-between gap-3 px-4 py-4 sm:px-5 transition-colors hover:bg-[#f3faf7] focus-visible:bg-[#f3faf7] focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-[var(--ss-ocean)]"
        href={routes["pusat-ai"] + "/" + item.id}
        onclick={(event) => follow(event, onNavigate)}
      >
        <span class="min-w-0 flex-1 basis-[200px]">
          <span class="flex flex-wrap items-center gap-x-2 gap-y-0.5">
            <span class="font-mono text-xs font-bold text-[var(--ss-ocean)]">{caseCode(item.id)}</span>
            <span class="font-semibold text-[var(--ss-coastal)] break-words">{item.tripSummary}</span>
          </span>
          <small class="mt-1 block text-xs font-normal text-[var(--ss-muted)] tabular-nums break-words">
            {#if item.nextDepartureLabel}
              Berangkat terdekat {item.nextDepartureLabel} ·
            {/if}
            {item.triggerLabel} · Pemicu terakhir {item.lastTriggerLabel}
          </small>
        </span>
        <span class="flex shrink-0 items-center gap-2">
          <Badge tone={caseStatusTone(item.status)} glyph={caseStatusGlyph(item.status)}>{caseStatusLabel(item.status)}</Badge>
          <DashboardIcon name="chevron-right" size={16} class="text-[var(--ss-muted)] transition-transform group-hover:translate-x-0.5 group-hover:text-[var(--ss-ocean)]" />
        </span>
      </a>
    {/each}
  </Card>
{:else}
  <Card>
    <p role="status" class="font-semibold">Belum ada Kasus.</p>
    <p class="mt-2 text-sm text-[var(--ss-muted)]">
      Kasus muncul otomatis saat Peringatan Gelombang BMKG melewati batas Kapal, atau saat Anda membuka Pemicu dari Maklumat Pelayaran dan Simulasi Badai.
    </p>
  </Card>
{/if}
