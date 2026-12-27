<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import Icon from "../../components/icons/DashboardIcon.svelte";
  import VesselFormDialog from "../../components/master/VesselFormDialog.svelte";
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
  let confirmingDeleteId = $state<string | null>(null);
  let editingId = $state<string | null>(null);

  let name = $state("");
  let vesselType = $state<VesselType>("speedboat");
  let capacity = $state(12);
  let maxWaveM = $state(1.5);

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  // State khusus tampilan mobile (pencarian, filter jenis, dan pop-up modal).
  let searchQuery = $state("");
  let typeFilter = $state<"all" | VesselType>("all");
  let vesselModalOpen = $state(false);

  const filteredMobileVessels = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return vessels.filter((v) => {
      if (typeFilter !== "all" && v.vessel_type !== typeFilter) return false;
      if (!q) return true;
      return v.name.toLowerCase().includes(q) || VESSEL_TYPE_LABELS[v.vessel_type].toLowerCase().includes(q);
    });
  });

  function vesselTypePillClass(type: VesselType): string {
    if (type === "cabin") return "bg-[#e7f4ec] text-[#216843]";
    if (type === "open_deck") return "bg-[#fff4da] text-[#885311]";
    return "bg-[#e5f4ef] text-[#176b73]";
  }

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

  function openCreateModal() {
    resetForm();
    feedback = "";
    vesselModalOpen = true;
  }

  function openEditModal(vessel: Vessel) {
    startEdit(vessel);
    vesselModalOpen = true;
  }

  function closeVesselModal() {
    vesselModalOpen = false;
    if (editingId) resetForm();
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
      vesselModalOpen = false;
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan data Kapal.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(vessel: Vessel) {
    if (!live || deletingId) return;
    deletingId = vessel.id;
    confirmingDeleteId = null;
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

<!-- ======================== TAMPILAN MOBILE (< 768px) ======================== -->
<div class="flex flex-col gap-5 md:hidden">
  {#if !live}
    <div class="flex items-center justify-between gap-3 rounded-2xl border border-[var(--ss-line)] bg-white p-3.5 shadow-[var(--ss-shadow-control)]">
      <div class="min-w-0">
        <Badge tone="info">Mode simulasi</Badge>
        <p class="mt-1.5 text-xs leading-relaxed text-[var(--ss-muted)]">
          Masuk ke akun Operator untuk mengelola data Kapal dari server.
        </p>
      </div>
      {#if onNavigate}
        <Button size="sm" onclick={() => onNavigate("/masuk")} class="shrink-0">Masuk</Button>
      {/if}
    </div>
  {/if}

  <!-- Hero Banner -->
  <section
    class="relative overflow-hidden rounded-[22px] bg-[#0f3949] px-5 py-6 text-white shadow-[0_14px_32px_-12px_#123b4a55]"
    aria-label="Ringkasan Daftar Kapal"
  >
    <img
      src="/images/hero-kapal-cepat.jpg"
      alt=""
      aria-hidden="true"
      class="pointer-events-none absolute inset-0 h-full w-full object-cover object-right opacity-55"
    />
    <div
      aria-hidden="true"
      class="pointer-events-none absolute inset-0 bg-[linear-gradient(105deg,#0c3140_0%,#0f3d4f_44%,rgba(14,57,73,0.68)_72%,rgba(14,57,73,0.35)_100%)]"
    ></div>

    <div class="relative z-10">
      <div class="inline-flex items-center gap-1.5 text-[11px] font-bold tracking-[0.09em] text-[#f4c27a] uppercase">
        <Icon name="compass" size={14} class="text-[#f4c27a]" />
        <span>Armada Penyeberangan</span>
      </div>

      <h1 class="mt-2.5 text-[28px] leading-[1.15] font-extrabold tracking-[-0.025em] text-white">
        Daftar Kapal
      </h1>
      <p class="mt-2 max-w-[245px] text-[13.5px] leading-relaxed text-white/85">
        Kelola armada, kapasitas penumpang, dan batas gelombang operasional.
      </p>

      <div class="mt-5 flex flex-wrap gap-2.5">
        <button
          type="button"
          onclick={openCreateModal}
          class="inline-flex min-h-[44px] flex-1 items-center justify-center gap-2 rounded-[13px] bg-[#f8bc5e] px-4 py-2.5 text-[13.5px] font-bold text-[#123b4a] shadow-[0_6px_16px_rgba(0,0,0,0.2)] transition active:scale-[0.98]"
        >
          <Icon name="plus" size={16} />
          <span>Tambah Kapal</span>
        </button>

        {#if live}
          <button
            type="button"
            onclick={() => loadVessels()}
            disabled={loading}
            class="inline-flex min-h-[44px] items-center justify-center rounded-[13px] border border-white/40 bg-[#123b4a]/65 px-4 py-2.5 text-[13.5px] font-semibold text-white backdrop-blur-[2px] transition active:scale-[0.98] disabled:opacity-60"
          >
            {loading ? "Memuat..." : "Muat ulang"}
          </button>
        {/if}
      </div>
    </div>
  </section>

  {#if feedback}
    <p
      role="status"
      class="rounded-xl border border-[#48A9A6]/40 bg-[#D5E9E3]/80 px-3.5 py-2.5 text-xs font-medium text-[var(--ss-coastal)]"
    >
      {feedback}
    </p>
  {/if}

  {#if listError}
    <p
      role="alert"
      class="rounded-xl border border-red-200 bg-red-50 px-3.5 py-2.5 text-xs font-medium text-red-700"
    >
      {listError}
    </p>
  {/if}

  <!-- Daftar Armada Kapal -->
  <section class="space-y-3.5" aria-labelledby="mobile-vessels-heading">
    <div>
      <h2 id="mobile-vessels-heading" class="text-[22px] leading-tight font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]">
        Armada Terdaftar
      </h2>
      <p class="mt-1 text-[13px] text-[var(--ss-muted)]">
        Batas gelombang dipakai agen AI untuk menilai Trip terdampak cuaca.
      </p>
    </div>

    <!-- Pencarian & Filter Jenis -->
    <div class="flex items-center gap-2.5">
      <div class="relative min-w-0 flex-1">
        <Icon
          name="search"
          size={17}
          class="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-[var(--ss-muted)]"
        />
        <input
          type="search"
          bind:value={searchQuery}
          placeholder="Cari nama kapal"
          aria-label="Cari nama kapal"
          class="min-h-[44px] w-full rounded-[13px] border border-[var(--ss-line)] bg-white pr-3 pl-10 text-[13.5px] text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/75 focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        />
      </div>

      <div class="relative shrink-0">
        <select
          bind:value={typeFilter}
          aria-label="Filter jenis kapal"
          class="min-h-[44px] appearance-none rounded-[13px] border border-[var(--ss-line)] bg-white py-2 pr-8 pl-3.5 text-[13.5px] font-bold text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        >
          <option value="all">Semua jenis</option>
          <option value="speedboat">Speedboat</option>
          <option value="cabin">Kabin</option>
          <option value="open_deck">Open Deck</option>
        </select>
        <Icon
          name="chevron-down"
          size={15}
          class="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-[var(--ss-coastal)]"
        />
      </div>
    </div>

    <!-- Daftar Kartu Kapal -->
    {#if !live}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Daftar Kapal akan tampil setelah Anda masuk.
      </div>
    {:else if loading}
      <div role="status" class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Memuat daftar Kapal...
      </div>
    {:else if vessels.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-6 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Belum ada Kapal terdaftar</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">
          Ketuk tombol Tambah Kapal di atas untuk mendaftarkan armada pertama.
        </p>
      </div>
    {:else if filteredMobileVessels.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Tidak ada Kapal yang cocok</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">Coba ubah kata kunci pencarian atau filter jenis.</p>
      </div>
    {:else}
      <div class="space-y-3">
        {#each filteredMobileVessels as vessel (vessel.id)}
          <article class="rounded-[18px] border border-[var(--ss-line)] bg-white p-4 shadow-[0_2px_10px_#123b4a0a]">
            <div class="flex items-start justify-between gap-2.5">
              <div class="flex min-w-0 items-center gap-3">
                <span class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-[#eef3f5] text-[var(--ss-coastal)]">
                  <Icon name="ship" size={20} />
                </span>
                <div class="min-w-0">
                  <h3 class="truncate text-[15px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {vessel.name}
                  </h3>
                  <p class="mt-0.5 text-[12.5px] text-[var(--ss-muted)]">
                    Armada {VESSEL_TYPE_LABELS[vessel.vessel_type]}
                  </p>
                </div>
              </div>

              <span class={["inline-flex shrink-0 items-center rounded-full px-2.5 py-1 text-[11.5px] font-semibold", vesselTypePillClass(vessel.vessel_type)]}>
                {VESSEL_TYPE_LABELS[vessel.vessel_type]}
              </span>
            </div>

            <div class="my-3.5 border-t border-[#edf2f4]"></div>

            <div class="flex items-start justify-between gap-3">
              <div class="flex items-start gap-2.5">
                <Icon name="users" size={16} class="mt-0.5 text-[var(--ss-muted)]" />
                <div>
                  <p class="text-[12px] text-[var(--ss-muted)]">Kapasitas</p>
                  <p class="mt-0.5 text-[14px] font-bold text-[var(--ss-coastal)]">
                    {vessel.capacity} orang
                  </p>
                </div>
              </div>

              <div class="shrink-0 text-right">
                <p class="text-[12px] text-[var(--ss-muted)]">Batas gelombang</p>
                <p class="mt-0.5 text-[14px] font-extrabold text-[var(--ss-coastal)]">
                  Maks {vessel.max_wave_m} m
                </p>
              </div>
            </div>

            <div class="mt-3.5 flex items-center gap-2 border-t border-[#f0f4f5] pt-3">
              <button
                type="button"
                onclick={() => openEditModal(vessel)}
                class="min-h-[36px] flex-1 rounded-[10px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
              >
                Ubah
              </button>
              {#if confirmingDeleteId === vessel.id}
                <button
                  type="button"
                  disabled={deletingId !== null}
                  onclick={() => handleDelete(vessel)}
                  class="min-h-[36px] rounded-[10px] bg-[#ad3737] px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-60"
                >
                  {deletingId === vessel.id ? "..." : "Yakin?"}
                </button>
                <button
                  type="button"
                  onclick={() => (confirmingDeleteId = null)}
                  class="min-h-[36px] rounded-[10px] px-2 py-1.5 text-xs font-semibold text-[var(--ss-muted)]"
                >
                  Batal
                </button>
              {:else}
                <button
                  type="button"
                  disabled={deletingId !== null}
                  onclick={() => (confirmingDeleteId = vessel.id)}
                  class="min-h-[36px] rounded-[10px] bg-[#ffeded] px-3 py-1.5 text-xs font-semibold text-[#a63737] transition active:scale-[0.98] disabled:opacity-60"
                >
                  Hapus
                </button>
              {/if}
            </div>
          </article>
        {/each}
      </div>
    {/if}
  </section>
</div>

<!-- Pop-up Modal Tambah / Ubah Kapal untuk Mobile -->
<VesselFormDialog
  open={vesselModalOpen}
  editing={editingId !== null}
  {live}
  {saving}
  {formError}
  bind:name
  bind:vesselType
  bind:capacity
  bind:maxWaveM
  onClose={closeVesselModal}
  onSubmit={handleSubmit}
/>

<!-- ======================== TAMPILAN TABLET & WEB (>= 768px) ======================== -->
<div class="hidden grid-cols-1 gap-5 md:grid">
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
