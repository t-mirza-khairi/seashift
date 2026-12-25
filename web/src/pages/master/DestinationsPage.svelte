<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import { ApiError } from "../../lib/api/client";
  import {
    createDestination,
    deleteDestination,
    KNOWN_SEA_AREAS,
    listDestinations,
    listSeaAreas,
    updateDestination,
    type Destination,
    type SeaArea,
  } from "../../lib/api/master";
  import { fetchLatestWeather } from "../../lib/api/weather";

  let {
    live = false,
    onNavigate,
  }: {
    live?: boolean;
    onNavigate?: (path: string) => void;
  } = $props();

  let destinations = $state<Destination[]>([]);
  let seaAreas = $state<SeaArea[]>([...KNOWN_SEA_AREAS]);
  let areaQuery = $state("");
  let loading = $state(false);
  let saving = $state(false);
  let deletingId = $state<string | null>(null);
  let editingId = $state<string | null>(null);

  let name = $state("");
  let seaAreaCode = $state("");

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  const filteredAreas = $derived.by(() => {
    const q = areaQuery.trim().toLowerCase();
    if (!q) return seaAreas;
    const matches = seaAreas.filter((area) => area.name.toLowerCase().includes(q));
    if (seaAreaCode && !matches.some((a) => a.code === seaAreaCode)) {
      const selected = seaAreas.find((a) => a.code === seaAreaCode);
      if (selected) return [selected, ...matches];
    }
    return matches;
  });

  function seaAreaLabel(code: string): string {
    const found = seaAreas.find((area) => area.code === code || area.name === code);
    return found ? found.name : code;
  }

  function mergeSeaAreas(fromApi: SeaArea[], fromWarnings: string[]): SeaArea[] {
    const byName = new Map<string, SeaArea>();
    for (const area of [...KNOWN_SEA_AREAS, ...fromApi]) {
      if (!byName.has(area.name)) {
        byName.set(area.name, { code: area.code, name: area.name });
      }
    }
    for (const warningName of fromWarnings) {
      const trimmed = warningName.trim();
      if (trimmed && !byName.has(trimmed)) {
        byName.set(trimmed, { code: trimmed, name: trimmed });
      }
    }
    return Array.from(byName.values()).sort((a, b) => a.name.localeCompare(b.name, "id"));
  }

  async function loadDestinations(signal?: AbortSignal) {
    loading = true;
    listError = "";
    try {
      const [dests, areasRes, weatherRes] = await Promise.all([
        listDestinations(signal),
        listSeaAreas(signal).catch(() => [] as SeaArea[]),
        fetchLatestWeather(signal).catch(() => null),
      ]);
      destinations = dests;
      const warningNames = weatherRes?.warnings.map((w) => w.sea_area_name) ?? [];
      seaAreas = mergeSeaAreas(areasRes, warningNames);
      if (!seaAreaCode && seaAreas.length > 0) {
        seaAreaCode = seaAreas[0].code;
      }
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      listError = err instanceof ApiError ? err.message : "Gagal memuat daftar Destinasi.";
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!live) return;
    const controller = new AbortController();
    void loadDestinations(controller.signal);
    return () => controller.abort();
  });

  function resetForm() {
    editingId = null;
    name = "";
    areaQuery = "";
    seaAreaCode = seaAreas[0]?.code ?? "";
    formError = "";
  }

  function startEdit(item: Destination) {
    editingId = item.id;
    name = item.name;
    areaQuery = "";
    seaAreaCode = item.sea_area_code;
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
      sea_area_code: seaAreaCode.trim(),
    };

    try {
      if (editingId) {
        const updated = await updateDestination(editingId, payload);
        destinations = destinations.map((d) => (d.id === updated.id ? updated : d));
        feedback = `Destinasi "${updated.name}" berhasil diperbarui.`;
      } else {
        const created = await createDestination(payload);
        destinations = [...destinations, created].sort((a, b) => a.name.localeCompare(b.name, "id"));
        feedback = `Destinasi "${created.name}" berhasil ditambahkan.`;
      }
      resetForm();
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan Destinasi.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(item: Destination) {
    if (!live || deletingId) return;
    deletingId = item.id;
    listError = "";
    feedback = "";
    try {
      await deleteDestination(item.id);
      destinations = destinations.filter((d) => d.id !== item.id);
      if (editingId === item.id) resetForm();
      feedback = `Destinasi "${item.name}" telah dihapus.`;
    } catch (err) {
      listError = err instanceof ApiError ? err.message : "Gagal menghapus Destinasi.";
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
          <Badge tone="warning">Belum masuk</Badge>
          <p class="mt-2 text-sm text-[var(--ss-muted)]">
            Masuk ke akun Operator untuk mengelola data Destinasi langsung dari server.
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
          {editingId ? "Ubah Destinasi" : "Tambah Destinasi Baru"}
        </h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">
          Hubungkan setiap Destinasi ke Perairan BMKG agar tinggi gelombang dan peringatan terpantau otomatis.
        </p>
      </div>
      {#if editingId}
        <Button size="sm" variant="ghost" onclick={resetForm}>Batal ubah</Button>
      {/if}
    </div>

    <form onsubmit={handleSubmit} class="mt-4 space-y-4" novalidate>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div>
          <label for="dest-name" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Nama Destinasi
          </label>
          <input
            id="dest-name"
            type="text"
            bind:value={name}
            placeholder="Contoh: Pulau Rubiah"
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>

        <div class="space-y-1.5">
          <label for="dest-sea-area" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Perairan BMKG ({seaAreas.length} pilihan)
          </label>
          {#if seaAreas.length > 8}
            <input
              type="search"
              bind:value={areaQuery}
              placeholder="Cari nama perairan BMKG…"
              disabled={!live || saving}
              aria-label="Cari perairan BMKG"
              class="w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[#f6f9f8] px-3 py-1.5 text-xs text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none disabled:bg-[var(--ss-warm)]"
            />
          {/if}
          <select
            id="dest-sea-area"
            bind:value={seaAreaCode}
            disabled={!live || saving || filteredAreas.length === 0}
            class="w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          >
            {#each filteredAreas as area (area.code)}
              <option value={area.code}>{area.name}</option>
            {/each}
          </select>
          <p class="text-[11px] text-[var(--ss-muted)]">
            Daftar perairan diambil langsung dari data pemantauan BMKG.
          </p>
        </div>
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
        <Button type="submit" loading={saving} disabled={!live || !seaAreaCode}>
          {editingId ? "Simpan Perubahan" : "Tambah Destinasi"}
        </Button>
        {#if editingId}
          <Button variant="secondary" onclick={resetForm} disabled={saving}>Batal</Button>
        {/if}
      </div>
    </form>
  </Card>

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-base font-bold text-[var(--ss-coastal)]">Daftar Destinasi</h2>
      {#if live}
        <Button size="sm" variant="secondary" onclick={() => loadDestinations()} disabled={loading}>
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
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Daftar Destinasi akan tampil setelah Anda masuk.</p>
    {:else if loading}
      <p role="status" class="mt-3 text-sm text-[var(--ss-muted)]">Memuat daftar Destinasi...</p>
    {:else if destinations.length === 0}
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Belum ada Destinasi terdaftar.</p>
    {:else}
      <div class="mt-4 overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="border-b border-[var(--ss-line)] text-xs text-[var(--ss-muted)]">
            <tr>
              <th class="pb-2.5 pr-4 font-semibold">Nama Destinasi</th>
              <th class="pb-2.5 pr-4 font-semibold">Perairan BMKG</th>
              <th class="pb-2.5 text-right font-semibold">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--ss-line)]">
            {#each destinations as item (item.id)}
              <tr>
                <td class="py-3 pr-4 font-semibold text-[var(--ss-coastal)]">{item.name}</td>
                <td class="py-3 pr-4">
                  <Badge tone="info">{seaAreaLabel(item.sea_area_code)}</Badge>
                </td>
                <td class="py-3 text-right">
                  <div class="inline-flex gap-2">
                    <Button size="sm" variant="secondary" onclick={() => startEdit(item)}>
                      Ubah
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      loading={deletingId === item.id}
                      disabled={deletingId !== null}
                      onclick={() => handleDelete(item)}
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
