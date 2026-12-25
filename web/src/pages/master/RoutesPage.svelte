<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import { ApiError } from "../../lib/api/client";
  import { formatRupiah } from "../../lib/format";
  import {
    createRoute,
    deleteRoute,
    listDestinations,
    listRoutes,
    updateRoute,
    type Destination,
    type Route,
  } from "../../lib/api/master";

  let {
    live = false,
    onNavigate,
  }: {
    live?: boolean;
    onNavigate?: (path: string) => void;
  } = $props();

  let routesList = $state<Route[]>([]);
  let destinations = $state<Destination[]>([]);
  let loading = $state(false);
  let saving = $state(false);
  let deletingId = $state<string | null>(null);
  let editingId = $state<string | null>(null);

  let name = $state("");
  let selectedDestinationIds = $state<string[]>([]);
  let extraCost = $state(0);

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  const destinationMap = $derived(new Map(destinations.map((d) => [d.id, d])));

  async function loadAll(signal?: AbortSignal) {
    loading = true;
    listError = "";
    try {
      const [r, d] = await Promise.all([listRoutes(signal), listDestinations(signal)]);
      routesList = r;
      destinations = d;
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      listError = err instanceof ApiError ? err.message : "Gagal memuat daftar Rute.";
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!live) return;
    const controller = new AbortController();
    void loadAll(controller.signal);
    return () => controller.abort();
  });

  function toggleDestination(id: string) {
    if (selectedDestinationIds.includes(id)) {
      selectedDestinationIds = selectedDestinationIds.filter((item) => item !== id);
    } else {
      selectedDestinationIds = [...selectedDestinationIds, id];
    }
  }

  function resetForm() {
    editingId = null;
    name = "";
    selectedDestinationIds = [];
    extraCost = 0;
    formError = "";
  }

  function startEdit(route: Route) {
    editingId = route.id;
    name = route.name;
    selectedDestinationIds = [...route.destination_ids];
    extraCost = route.extra_cost;
    formError = "";
    feedback = "";
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!live || saving) return;

    saving = true;
    formError = "";
    feedback = "";
    const payload = {
      name: name.trim(),
      destination_ids: selectedDestinationIds,
      extra_cost: Number(extraCost),
    };

    try {
      if (editingId) {
        const updated = await updateRoute(editingId, payload);
        routesList = routesList.map((r) => (r.id === updated.id ? updated : r));
        feedback = `Rute "${updated.name}" berhasil diperbarui.`;
      } else {
        const created = await createRoute(payload);
        routesList = [...routesList, created].sort((a, b) => a.name.localeCompare(b.name, "id"));
        feedback = `Rute "${created.name}" berhasil ditambahkan.`;
      }
      resetForm();
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan Rute.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(route: Route) {
    if (!live || deletingId) return;
    deletingId = route.id;
    listError = "";
    feedback = "";
    try {
      await deleteRoute(route.id);
      routesList = routesList.filter((r) => r.id !== route.id);
      if (editingId === route.id) resetForm();
      feedback = `Rute "${route.name}" telah dihapus.`;
    } catch (err) {
      listError = err instanceof ApiError ? err.message : "Gagal menghapus Rute.";
    } finally {
      deletingId = null;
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
            Masuk ke akun Operator untuk mengelola data Rute langsung dari server.
          </p>
        </div>
        {#if onNavigate}
          <Button onclick={() => onNavigate("/masuk")}>Masuk sekarang</Button>
        {/if}
      </div>
    </Card>
  {/if}

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <h2 class="text-base font-bold text-[var(--ss-coastal)]">
          {editingId ? "Ubah Rute" : "Tambah Rute Baru"}
        </h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">
          Gabungkan satu atau beberapa Destinasi menjadi Rute beserta biaya tambahannya jika dijadikan Rute alternatif.
        </p>
      </div>
      {#if editingId}
        <Button size="sm" variant="ghost" onclick={resetForm}>Batal ubah</Button>
      {/if}
    </div>

    <form onsubmit={handleSubmit} class="mt-4 space-y-4" novalidate>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div>
          <label for="route-name" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Nama Rute
          </label>
          <input
            id="route-name"
            type="text"
            bind:value={name}
            placeholder="Contoh: Rute Iboih — Rubiah"
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>

        <div>
          <label for="route-extra-cost" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Biaya Tambahan (Rp)
          </label>
          <input
            id="route-extra-cost"
            type="number"
            min="0"
            step="1000"
            bind:value={extraCost}
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>
      </div>

      <div>
        <span class="block text-xs font-semibold text-[var(--ss-coastal)]">
          Pilih Destinasi (minimal 1)
        </span>
        {#if !live}
          <p class="mt-1.5 text-xs text-[var(--ss-muted)]">Masuk untuk memilih daftar Destinasi Operator.</p>
        {:else if destinations.length === 0}
          <div class="mt-1.5 flex flex-wrap items-center gap-2 rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-3 text-xs text-[var(--ss-muted)]">
            <span>Belum ada Destinasi. Buat Destinasi terlebih dahulu.</span>
            {#if onNavigate}
              <Button size="sm" variant="secondary" onclick={() => onNavigate("/dashboard/destinasi")}>
                Buka Destinasi
              </Button>
            {/if}
          </div>
        {:else}
          <div class="mt-2 flex flex-wrap gap-2">
            {#each destinations as dest (dest.id)}
              <label
                class="inline-flex cursor-pointer items-center gap-2 rounded-[var(--ss-radius-control)] border px-3 py-2 text-xs font-medium transition {selectedDestinationIds.includes(dest.id)
                  ? 'border-[var(--ss-ocean)] bg-[var(--ss-mint)]/60 text-[var(--ss-coastal)]'
                  : 'border-[var(--ss-line)] bg-white text-[var(--ss-muted)] hover:border-[var(--ss-aqua)]'}"
              >
                <input
                  type="checkbox"
                  checked={selectedDestinationIds.includes(dest.id)}
                  disabled={!live || saving}
                  onchange={() => toggleDestination(dest.id)}
                  class="accent-[var(--ss-ocean)]"
                />
                <span>{dest.name}</span>
                <span class="text-[10px] opacity-75">({dest.sea_area_code})</span>
              </label>
            {/each}
          </div>
        {/if}
      </div>

      {#if formError}
        <p
          role="alert"
          class="rounded-[var(--ss-radius-control)] border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs font-medium text-red-700"
        >
          {formError}
        </p>
      {/if}

      {#if feedback}
        <p
          role="status"
          class="rounded-[var(--ss-radius-control)] border border-[#48A9A6]/40 bg-[#D5E9E3]/70 px-3.5 py-2.5 text-xs font-medium text-[var(--ss-coastal)]"
        >
          {feedback}
        </p>
      {/if}

      <div class="flex flex-wrap gap-2">
        <Button type="submit" loading={saving} disabled={!live}>
          {editingId ? "Simpan Perubahan" : "Tambah Rute"}
        </Button>
        {#if editingId}
          <Button variant="secondary" onclick={resetForm} disabled={saving}>Batal</Button>
        {/if}
      </div>
    </form>
  </Card>

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-base font-bold text-[var(--ss-coastal)]">Daftar Rute</h2>
      {#if live}
        <Button size="sm" variant="secondary" onclick={() => loadAll()} disabled={loading}>
          Muat ulang
        </Button>
      {/if}
    </div>

    {#if listError}
      <p
        role="alert"
        class="mt-3 rounded-[var(--ss-radius-control)] border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs font-medium text-red-700"
      >
        {listError}
      </p>
    {/if}

    {#if !live}
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Daftar Rute akan tampil setelah Anda masuk.</p>
    {:else if loading}
      <p role="status" class="mt-3 text-sm text-[var(--ss-muted)]">Memuat daftar Rute...</p>
    {:else if routesList.length === 0}
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Belum ada Rute terdaftar.</p>
    {:else}
      <div class="mt-4 overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="border-b border-[var(--ss-line)] text-xs text-[var(--ss-muted)]">
            <tr>
              <th class="pb-2.5 pr-4 font-semibold">Nama Rute</th>
              <th class="pb-2.5 pr-4 font-semibold">Destinasi</th>
              <th class="pb-2.5 pr-4 font-semibold">Biaya Tambahan</th>
              <th class="pb-2.5 text-right font-semibold">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--ss-line)]">
            {#each routesList as route (route.id)}
              <tr>
                <td class="py-3 pr-4 font-semibold text-[var(--ss-coastal)]">{route.name}</td>
                <td class="py-3 pr-4">
                  <div class="flex flex-wrap gap-1.5">
                    {#each route.destination_ids as destId (destId)}
                      <Badge tone="neutral">{destinationMap.get(destId)?.name ?? destId.slice(0, 8)}</Badge>
                    {/each}
                  </div>
                </td>
                <td class="py-3 pr-4 text-[var(--ss-muted)]">{formatRupiah(route.extra_cost)}</td>
                <td class="py-3 text-right">
                  <div class="inline-flex gap-2">
                    <Button size="sm" variant="secondary" onclick={() => startEdit(route)}>
                      Ubah
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      loading={deletingId === route.id}
                      disabled={deletingId !== null}
                      onclick={() => handleDelete(route)}
                    >
                      Hapus
                    </Button>
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </Card>
</div>
