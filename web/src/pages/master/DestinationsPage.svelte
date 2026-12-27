<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import Icon from "../../components/icons/DashboardIcon.svelte";
  import DestinationFormDialog from "../../components/master/DestinationFormDialog.svelte";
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
  let confirmingDeleteId = $state<string | null>(null);
  let editingId = $state<string | null>(null);

  let name = $state("");
  let seaAreaCode = $state("");

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  // State khusus tampilan mobile (pencarian, filter perairan, dan pop-up modal).
  let searchQuery = $state("");
  let seaAreaFilter = $state("all");
  let destinationModalOpen = $state(false);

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

  const usedSeaAreas = $derived.by(() => {
    const map = new Map<string, string>();
    for (const item of destinations) {
      if (!map.has(item.sea_area_code)) {
        map.set(item.sea_area_code, seaAreaLabel(item.sea_area_code));
      }
    }
    return Array.from(map.entries())
      .map(([code, label]) => ({ code, label }))
      .sort((a, b) => a.label.localeCompare(b.label, "id"));
  });

  const filteredMobileDestinations = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return destinations
      .map((item) => ({ item, areaName: seaAreaLabel(item.sea_area_code) }))
      .filter(({ item, areaName }) => {
        if (seaAreaFilter !== "all" && item.sea_area_code !== seaAreaFilter) return false;
        if (!q) return true;
        return (
          item.name.toLowerCase().includes(q) ||
          areaName.toLowerCase().includes(q) ||
          item.sea_area_code.toLowerCase().includes(q)
        );
      });
  });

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

  function openCreateModal() {
    resetForm();
    feedback = "";
    destinationModalOpen = true;
  }

  function openEditModal(item: Destination) {
    startEdit(item);
    destinationModalOpen = true;
  }

  function closeDestinationModal() {
    destinationModalOpen = false;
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
      destinationModalOpen = false;
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan Destinasi.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(item: Destination) {
    if (!live || deletingId) return;
    deletingId = item.id;
    confirmingDeleteId = null;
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

<!-- ======================== TAMPILAN MOBILE (< 768px) ======================== -->
<div class="flex flex-col gap-5 md:hidden">
  {#if !live}
    <div class="flex items-center justify-between gap-3 rounded-2xl border border-[var(--ss-line)] bg-white p-3.5 shadow-[var(--ss-shadow-control)]">
      <div class="min-w-0">
        <Badge tone="warning">Belum masuk</Badge>
        <p class="mt-1.5 text-xs leading-relaxed text-[var(--ss-muted)]">
          Masuk ke akun Operator untuk mengelola data Destinasi dari server.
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
    aria-label="Ringkasan Daftar Destinasi"
  >
    <img
      src="/images/pulau-tropis.jpg"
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
        <span>Destinasi Bahari</span>
      </div>

      <h1 class="mt-2.5 text-[28px] leading-[1.15] font-extrabold tracking-[-0.025em] text-white">
        Daftar Destinasi
      </h1>
      <p class="mt-2 max-w-[260px] text-[13.5px] leading-relaxed text-white/85">
        Hubungkan destinasi ke Perairan BMKG agar tinggi gelombang dan peringatan terpantau otomatis.
      </p>

      <div class="mt-5 flex flex-wrap gap-2.5">
        <button
          type="button"
          onclick={openCreateModal}
          class="inline-flex min-h-[44px] flex-1 items-center justify-center gap-2 rounded-[13px] bg-[#f8bc5e] px-4 py-2.5 text-[13.5px] font-bold text-[#123b4a] shadow-[0_6px_16px_rgba(0,0,0,0.2)] transition active:scale-[0.98]"
        >
          <Icon name="plus" size={16} />
          <span>Tambah Destinasi</span>
        </button>

        {#if live}
          <button
            type="button"
            onclick={() => loadDestinations()}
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

  <!-- Daftar Destinasi Terdaftar -->
  <section class="space-y-3.5" aria-labelledby="mobile-destinations-heading">
    <div>
      <h2 id="mobile-destinations-heading" class="text-[22px] leading-tight font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]">
        Destinasi Terdaftar
      </h2>
      <p class="mt-1 text-[13px] text-[var(--ss-muted)]">
        Setiap destinasi dipantau otomatis berdasarkan data perairan BMKG.
      </p>
    </div>

    <!-- Pencarian & Filter Perairan -->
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
          placeholder="Cari nama destinasi"
          aria-label="Cari nama destinasi"
          class="min-h-[44px] w-full rounded-[13px] border border-[var(--ss-line)] bg-white pr-3 pl-10 text-[13.5px] text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/75 focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        />
      </div>

      <div class="relative shrink-0 max-w-[44%]">
        <select
          bind:value={seaAreaFilter}
          aria-label="Filter perairan BMKG"
          class="min-h-[44px] w-full appearance-none truncate rounded-[13px] border border-[var(--ss-line)] bg-white py-2 pr-8 pl-3.5 text-[13.5px] font-bold text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        >
          <option value="all">Semua perairan</option>
          {#each usedSeaAreas as area (area.code)}
            <option value={area.code}>{area.label}</option>
          {/each}
        </select>
        <Icon
          name="chevron-down"
          size={15}
          class="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-[var(--ss-coastal)]"
        />
      </div>
    </div>

    <!-- Daftar Kartu Destinasi -->
    {#if !live}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Daftar Destinasi akan tampil setelah Anda masuk.
      </div>
    {:else if loading}
      <div role="status" class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Memuat daftar Destinasi...
      </div>
    {:else if destinations.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-6 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Belum ada Destinasi terdaftar</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">
          Ketuk tombol Tambah Destinasi di atas untuk mendaftarkan tujuan pertama.
        </p>
      </div>
    {:else if filteredMobileDestinations.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Tidak ada Destinasi yang cocok</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">Coba ubah kata kunci pencarian atau filter perairan.</p>
      </div>
    {:else}
      <div class="space-y-3">
        {#each filteredMobileDestinations as { item, areaName } (item.id)}
          <article class="rounded-[18px] border border-[var(--ss-line)] bg-white p-4 shadow-[0_2px_10px_#123b4a0a]">
            <div class="flex items-start justify-between gap-2.5">
              <div class="flex min-w-0 items-center gap-3">
                <span class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-[#eef3f5] text-[var(--ss-coastal)]">
                  <Icon name="map-pin" size={20} />
                </span>
                <div class="min-w-0">
                  <h3 class="truncate text-[15px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {item.name}
                  </h3>
                  <p class="mt-0.5 text-[12.5px] text-[var(--ss-muted)]">
                    Destinasi Wisata Bahari
                  </p>
                </div>
              </div>

              <span class="inline-flex shrink-0 items-center rounded-full bg-[#e5f4ef] px-2.5 py-1 text-[11.5px] font-semibold text-[#176b73]">
                BMKG
              </span>
            </div>

            <div class="my-3.5 border-t border-[#edf2f4]"></div>

            <div class="flex items-start justify-between gap-3">
              <div class="flex min-w-0 items-start gap-2.5">
                <Icon name="waves" size={16} class="mt-0.5 text-[var(--ss-muted)]" />
                <div class="min-w-0">
                  <p class="text-[12px] text-[var(--ss-muted)]">Perairan BMKG</p>
                  <p class="mt-0.5 text-[14px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {areaName}
                  </p>
                </div>
              </div>

              {#if item.sea_area_code !== areaName}
                <div class="shrink-0 text-right">
                  <p class="text-[12px] text-[var(--ss-muted)]">Kode</p>
                  <p class="mt-0.5 text-[13.5px] font-extrabold text-[var(--ss-coastal)]">
                    {item.sea_area_code}
                  </p>
                </div>
              {/if}
            </div>

            <div class="mt-3.5 flex items-center gap-2 border-t border-[#f0f4f5] pt-3">
              <button
                type="button"
                onclick={() => openEditModal(item)}
                class="min-h-[36px] flex-1 rounded-[10px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
              >
                Ubah
              </button>
              {#if confirmingDeleteId === item.id}
                <button
                  type="button"
                  disabled={deletingId !== null}
                  onclick={() => handleDelete(item)}
                  class="min-h-[36px] rounded-[10px] bg-[#ad3737] px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-60"
                >
                  {deletingId === item.id ? "..." : "Yakin?"}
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
                  onclick={() => (confirmingDeleteId = item.id)}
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

<!-- Pop-up Modal Tambah / Ubah Destinasi untuk Mobile -->
<DestinationFormDialog
  open={destinationModalOpen}
  editing={editingId !== null}
  {live}
  {saving}
  {formError}
  {seaAreas}
  {filteredAreas}
  bind:name
  bind:areaQuery
  bind:seaAreaCode
  onClose={closeDestinationModal}
  onSubmit={handleSubmit}
/>

<!-- ======================== TAMPILAN TABLET & WEB (>= 768px) ======================== -->
<div class="hidden grid-cols-1 gap-5 md:grid">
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
