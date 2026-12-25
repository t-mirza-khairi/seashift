<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import { ApiError } from "../../lib/api/client";
  import {
    createVessel,
    deleteVessel,
    listVessels,
    updateVessel,
    VESSEL_TYPE_LABELS,
    type Vessel,
    type VesselType,
  } from "../../lib/api/master";

  let {
    live = false,
    onNavigate,
  }: {
    live?: boolean;
    onNavigate?: (path: string) => void;
  } = $props();

  let vessels = $state<Vessel[]>([]);
  let loading = $state(false);
  let saving = $state(false);
  let deletingId = $state<string | null>(null);
  let editingId = $state<string | null>(null);

  let name = $state("");
  let vesselType = $state<VesselType>("speedboat");
  let capacity = $state(12);
  let maxWaveM = $state(1.5);

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  async function loadVessels(signal?: AbortSignal) {
    loading = true;
    listError = "";
    try {
      vessels = await listVessels(signal);
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      listError = err instanceof ApiError ? err.message : "Gagal memuat daftar Kapal.";
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    if (!live) return;
    const controller = new AbortController();
    void loadVessels(controller.signal);
    return () => controller.abort();
  });

  function resetForm() {
    editingId = null;
    name = "";
    vesselType = "speedboat";
    capacity = 12;
    maxWaveM = 1.5;
    formError = "";
  }

  function startEdit(vessel: Vessel) {
    editingId = vessel.id;
    name = vessel.name;
    vesselType = vessel.vessel_type;
    capacity = vessel.capacity;
    maxWaveM = vessel.max_wave_m;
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
      vessel_type: vesselType,
      capacity: Number(capacity),
      max_wave_m: Number(maxWaveM),
    };

    try {
      if (editingId) {
        const updated = await updateVessel(editingId, payload);
        vessels = vessels.map((v) => (v.id === updated.id ? updated : v));
        feedback = `Kapal "${updated.name}" berhasil diperbarui.`;
      } else {
        const created = await createVessel(payload);
        vessels = [...vessels, created].sort((a, b) => a.name.localeCompare(b.name, "id"));
        feedback = `Kapal "${created.name}" berhasil ditambahkan.`;
      }
      resetForm();
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan data Kapal.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(vessel: Vessel) {
    if (!live || deletingId) return;
    deletingId = vessel.id;
    listError = "";
    feedback = "";
    try {
      await deleteVessel(vessel.id);
      vessels = vessels.filter((v) => v.id !== vessel.id);
      if (editingId === vessel.id) resetForm();
      feedback = `Kapal "${vessel.name}" telah dihapus.`;
    } catch (err) {
      listError = err instanceof ApiError ? err.message : "Gagal menghapus Kapal.";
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
            Masuk ke akun Operator untuk mengelola data Kapal langsung dari server.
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
          {editingId ? "Ubah Data Kapal" : "Tambah Kapal Baru"}
        </h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">
          Batas gelombang Kapal dipakai agen AI untuk menilai Trip yang terdampak cuaca.
        </p>
      </div>
      {#if editingId}
        <Button size="sm" variant="ghost" onclick={resetForm}>Batal ubah</Button>
      {/if}
    </div>

    <form onsubmit={handleSubmit} class="mt-4 space-y-4" novalidate>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div>
          <label for="vessel-name" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Nama Kapal
          </label>
          <input
            id="vessel-name"
            type="text"
            bind:value={name}
            placeholder="Contoh: KM Sabang Jaya"
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>

        <div>
          <label for="vessel-type" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Jenis Kapal
          </label>
          <select
            id="vessel-type"
            bind:value={vesselType}
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          >
            <option value="speedboat">Speedboat</option>
            <option value="cabin">Kabin</option>
            <option value="open_deck">Open Deck</option>
          </select>
        </div>

        <div>
          <label for="vessel-capacity" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Kapasitas (orang)
          </label>
          <input
            id="vessel-capacity"
            type="number"
            min="1"
            step="1"
            bind:value={capacity}
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>

        <div>
          <label for="vessel-max-wave" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Batas Gelombang Maksimal (meter)
          </label>
          <input
            id="vessel-max-wave"
            type="number"
            min="0"
            max="99.99"
            step="0.1"
            bind:value={maxWaveM}
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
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
        <Button type="submit" loading={saving} disabled={!live}>
          {editingId ? "Simpan Perubahan" : "Tambah Kapal"}
        </Button>
        {#if editingId}
          <Button variant="secondary" onclick={resetForm} disabled={saving}>Batal</Button>
        {/if}
      </div>
    </form>
  </Card>

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-base font-bold text-[var(--ss-coastal)]">Daftar Kapal</h2>
      {#if live}
        <Button size="sm" variant="secondary" onclick={() => loadVessels()} disabled={loading}>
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
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Daftar Kapal akan tampil setelah Anda masuk.</p>
    {:else if loading}
      <p role="status" class="mt-3 text-sm text-[var(--ss-muted)]">Memuat daftar Kapal...</p>
    {:else if vessels.length === 0}
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Belum ada Kapal terdaftar. Tambahkan Kapal pertama di atas.</p>
    {:else}
      <div class="mt-4 overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="border-b border-[var(--ss-line)] text-xs text-[var(--ss-muted)]">
            <tr>
              <th class="pb-2.5 pr-4 font-semibold">Nama Kapal</th>
              <th class="pb-2.5 pr-4 font-semibold">Jenis</th>
              <th class="pb-2.5 pr-4 font-semibold">Kapasitas</th>
              <th class="pb-2.5 pr-4 font-semibold">Batas Gelombang</th>
              <th class="pb-2.5 text-right font-semibold">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--ss-line)]">
            {#each vessels as vessel (vessel.id)}
              <tr>
                <td class="py-3 pr-4 font-semibold text-[var(--ss-coastal)]">{vessel.name}</td>
                <td class="py-3 pr-4">
                  <Badge tone="info">{VESSEL_TYPE_LABELS[vessel.vessel_type]}</Badge>
                </td>
                <td class="py-3 pr-4 text-[var(--ss-muted)]">{vessel.capacity} orang</td>
                <td class="py-3 pr-4 text-[var(--ss-muted)]">{vessel.max_wave_m} m</td>
                <td class="py-3 text-right">
                  <div class="inline-flex gap-2">
                    <Button size="sm" variant="secondary" onclick={() => startEdit(vessel)}>
                      Ubah
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      loading={deletingId === vessel.id}
                      disabled={deletingId !== null}
                      onclick={() => handleDelete(vessel)}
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
