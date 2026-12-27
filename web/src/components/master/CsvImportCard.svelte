<script lang="ts">
  import Card from "../ui/Card.svelte";
  import Button from "../ui/Button.svelte";
  import Badge from "../ui/Badge.svelte";
  import { ApiError } from "../../lib/api/client";
  import { importCsv, type CsvImportKind, type CsvImportResult } from "../../lib/api/master";

  let {
    kind,
    live = false,
    embedded = false,
    onImported,
  }: {
    kind: CsvImportKind;
    live?: boolean;
    embedded?: boolean;
    onImported?: () => void;
  } = $props();

  let selectedFile = $state<File | null>(null);
  let inputEl = $state<HTMLInputElement | null>(null);
  let uploading = $state(false);
  let errorMsg = $state("");
  let result = $state<CsvImportResult | null>(null);

  const meta = $derived(
    kind === "trips"
      ? {
          title: "Impor CSV Trip",
          description: "Unggah file CSV UTF-8 (pemisah koma atau titik koma) untuk menambah beberapa Trip sekaligus.",
          columns: "route,vessel,departure_at",
          example: "Rute Iboih,KM Sabang Jaya,2027-01-10T07:00:00+07:00",
        }
      : {
          title: "Impor CSV Peserta",
          description: "Unggah file CSV UTF-8 untuk mendaftarkan beberapa Peserta ke Trip yang sudah ada.",
          columns: "route,vessel,departure_at,name,whatsapp,amount_paid,return_date",
          example: "Rute Iboih,KM Sabang Jaya,2027-01-10T07:00:00+07:00,Rina Putri,6281234567890,750000,2027-01-12",
        },
  );

  function handleFileChange(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    selectedFile = input.files?.[0] ?? null;
    errorMsg = "";
    result = null;
  }

  async function handleUpload(event: SubmitEvent) {
    event.preventDefault();
    if (!selectedFile) {
      errorMsg = "Pilih file CSV terlebih dahulu.";
      return;
    }

    uploading = true;
    errorMsg = "";
    result = null;
    try {
      const res = await importCsv(kind, selectedFile);
      result = res;
      if (res.imported > 0) {
        onImported?.();
      }
      selectedFile = null;
      if (inputEl) inputEl.value = "";
    } catch (err) {
      errorMsg = err instanceof ApiError ? err.message : "Gagal mengimpor file CSV.";
    } finally {
      uploading = false;
    }
  }
</script>

{#snippet body()}
  {#if !embedded}
    <div class="flex flex-wrap items-start justify-between gap-2">
      <div>
        <h2 class="text-base font-bold text-[var(--ss-coastal)]">{meta.title}</h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">{meta.description}</p>
      </div>
      <Badge tone="info">CSV UTF-8</Badge>
    </div>
  {:else}
    <div class="flex items-start justify-between gap-2">
      <p class="text-xs leading-relaxed text-[var(--ss-muted)]">{meta.description}</p>
      <Badge tone="info" class="shrink-0">CSV UTF-8</Badge>
    </div>
  {/if}

  <div class="mt-4 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-3 text-xs">
    <p class="font-semibold text-[var(--ss-coastal)]">Kolom wajib:</p>
    <code class="mt-1 block overflow-x-auto text-[11px] text-[var(--ss-ocean)]">{meta.columns}</code>
    <p class="mt-2 font-semibold text-[var(--ss-coastal)]">Contoh baris:</p>
    <code class="mt-1 block overflow-x-auto text-[11px] text-[var(--ss-muted)]">{meta.example}</code>
  </div>

  {#if !live}
    <p class="mt-4 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] px-3.5 py-2.5 text-xs text-[var(--ss-muted)]">
      Masuk ke akun Operator untuk mengimpor file CSV ke server.
    </p>
  {:else}
    <form onsubmit={handleUpload} class={["mt-4 flex gap-3", embedded ? "flex-col" : "flex-wrap items-center"]}>
      <input
        bind:this={inputEl}
        type="file"
        accept=".csv,text/csv"
        onchange={handleFileChange}
        aria-label={meta.title}
        class="block min-w-0 flex-1 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-xs text-[var(--ss-coastal)] file:mr-3 file:rounded-lg file:border-0 file:bg-[var(--ss-mint)] file:px-3 file:py-1.5 file:text-xs file:font-semibold file:text-[var(--ss-coastal)] hover:border-[var(--ss-aqua)]"
      />
      <Button type="submit" loading={uploading} disabled={!selectedFile || uploading} class={embedded ? "w-full" : ""}>
        {uploading ? "Mengimpor..." : "Unggah CSV"}
      </Button>
    </form>
  {/if}

  {#if errorMsg}
    <p
      role="alert"
      class="mt-3 rounded-[var(--ss-radius-control)] border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs font-medium text-red-700"
    >
      {errorMsg}
    </p>
  {/if}

  {#if result}
    <div
      role="status"
      class="mt-4 space-y-3 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-3.5 text-xs"
    >
      <div class="flex flex-wrap items-center gap-2">
        <Badge tone={result.imported > 0 ? "success" : "neutral"}>
          {result.imported} baris berhasil diimpor
        </Badge>
        {#if result.failed.length > 0}
          <Badge tone="danger">{result.failed.length} baris gagal</Badge>
        {/if}
      </div>

      {#if result.failed.length > 0}
        <div class="overflow-x-auto rounded-lg border border-[var(--ss-line)] bg-white">
          <table class="w-full text-left text-xs">
            <thead class="border-b border-[var(--ss-line)] bg-[var(--ss-warm)] text-[var(--ss-muted)]">
              <tr>
                <th class="px-3 py-2 font-semibold">Baris</th>
                <th class="px-3 py-2 font-semibold">Alasan gagal</th>
              </tr>
            </thead>
            <tbody class="divide-y divide-[var(--ss-line)]">
              {#each result.failed as item (`${item.row}-${item.reason}`)}
                <tr>
                  <td class="px-3 py-2 font-mono font-semibold text-[var(--ss-coastal)]">{item.row}</td>
                  <td class="px-3 py-2 text-red-700">{item.reason}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

{#if embedded}
  <div>{@render body()}</div>
{:else}
  <Card>{@render body()}</Card>
{/if}
