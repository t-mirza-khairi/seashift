<script lang="ts">
  import Badge from "../../components/ui/Badge.svelte";
  import Card from "../../components/ui/Card.svelte";
  import { caseStatusGlyph, caseStatusLabel, caseStatusTone, triggerKindLabel } from "../../lib/caseLabels";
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
  let endpointMissing = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    const controller = new AbortController();
    loading = true;
    error = null;
    endpointMissing = false;
    listCases(controller.signal)
      .then((res) => {
        apiItems = res.data;
      })
      .catch((e) => {
        if (e instanceof ApiError && e.code === "aborted") return;
        if (e instanceof ApiError && (e.status === 404 || e.status === 405 || e.status === 501)) {
          endpointMissing = true;
          apiItems = [];
        } else {
          error = e instanceof ApiError ? e.message : "Gagal memuat daftar Kasus.";
        }
      })
      .finally(() => {
        loading = false;
      });
    return () => controller.abort();
  });

  const filteredApi = $derived(
    apiItems.filter(
      (item) =>
        filter === "all" ||
        item.status === "submitted" ||
        item.status === "needs_manual_handling",
    ),
  );

  const fallbackSessionCases = $derived(
    extraCases.filter(
      (item) =>
        !apiItems.some((api) => api.id === item.id) &&
        (filter === "all" ||
          item.status === "submitted" ||
          item.status === "needs_manual_handling"),
    ),
  );
</script>

{#if loading}
  <Card><p role="status">Memuat daftar Kasus…</p></Card>
{:else if error}
  <Card><p role="alert">{error}</p></Card>
{:else if filteredApi.length > 0 || fallbackSessionCases.length > 0}
  <Card class="divide-y divide-[var(--ss-line)]">
    {#each filteredApi as item (item.id)}
      <a class="flex flex-wrap items-center justify-between gap-3 py-4"
        href={routes["pusat-ai"] + "/" + item.id} onclick={(event) => follow(event, onNavigate)}>
        <span class="min-w-0 font-semibold">
          {triggerKindLabel(item.trigger_kind)}
          <small class="block font-normal text-[var(--ss-muted)]">
            {item.id} · {item.trip_count} Trip · {formatWib(item.created_at)}
          </small>
        </span>
        <Badge tone={caseStatusTone(item.status)} glyph={caseStatusGlyph(item.status)}>{caseStatusLabel(item.status)}</Badge>
      </a>
    {/each}
    {#each fallbackSessionCases as item (item.id)}
      <a class="flex flex-wrap items-center justify-between gap-3 py-4"
        href={routes["pusat-ai"] + "/" + item.id} onclick={(event) => follow(event, onNavigate)}>
        <span class="min-w-0 font-semibold">
          {item.title}
          <small class="block font-normal text-[var(--ss-muted)]">
            {item.id} · {item.tripCount} Trip · {item.dateLabel}
          </small>
        </span>
        <Badge tone={caseStatusTone(item.status)} glyph={caseStatusGlyph(item.status)}>{caseStatusLabel(item.status)}</Badge>
      </a>
    {/each}
  </Card>
{:else if endpointMissing}
  <Card>
    <p role="status">Belum ada Kasus yang tercatat.</p>
    <p class="mt-2 text-sm text-[var(--ss-muted)]">
      Kasus yang dibuka dari Simulasi Badai atau Maklumat Pelayaran akan langsung tampil di sini dan dapat dibuka jejak agennya.
    </p>
  </Card>
{:else}
  <Card><p>Belum ada Kasus untuk ditampilkan.</p></Card>
{/if}
