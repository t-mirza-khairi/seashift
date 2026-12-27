<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import Icon from "../../components/icons/DashboardIcon.svelte";
  import RouteFormDialog from "../../components/master/RouteFormDialog.svelte";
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
  let confirmingDeleteId = $state<string | null>(null);
  let editingId = $state<string | null>(null);

  let name = $state("");
  let selectedDestinationIds = $state<string[]>([]);
  let extraCost = $state(0);

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  // State khusus tampilan mobile (pencarian, filter destinasi, dan pop-up modal).
  let searchQuery = $state("");
  let destinationFilter = $state("all");
  let routeModalOpen = $state(false);

  const destinationMap = $derived(new Map(destinations.map((d) => [d.id, d])));

  const usedDestinations = $derived.by(() => {
    const map = new Map<string, string>();
    for (const route of routesList) {
      for (const destId of route.destination_ids) {
        if (!map.has(destId)) {
          map.set(destId, destinationMap.get(destId)?.name ?? destId.slice(0, 8));
        }
      }
    }
    return Array.from(map.entries())
      .map(([id, label]) => ({ id, label }))
      .sort((a, b) => a.label.localeCompare(b.label, "id"));
  });

  const filteredMobileRoutes = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return routesList.filter((route) => {
      if (destinationFilter !== "all" && !route.destination_ids.includes(destinationFilter)) {
        return false;
      }
      if (!q) return true;
      if (route.name.toLowerCase().includes(q)) return true;
      return route.destination_ids.some((id) =>
        (destinationMap.get(id)?.name ?? id).toLowerCase().includes(q),
      );
    });
  });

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

  function openCreateModal() {
    resetForm();
    feedback = "";
    routeModalOpen = true;
  }

  function openEditModal(route: Route) {
    startEdit(route);
    routeModalOpen = true;
  }

  function closeRouteModal() {
    routeModalOpen = false;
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
      routeModalOpen = false;
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan Rute.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(route: Route) {
    if (!live || deletingId) return;
    deletingId = route.id;
    confirmingDeleteId = null;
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

<!-- ======================== TAMPILAN MOBILE (< 768px) ======================== -->
<div class="flex flex-col gap-5 md:hidden">
  {#if !live}
    <div class="flex items-center justify-between gap-3 rounded-2xl border border-[var(--ss-line)] bg-white p-3.5 shadow-[var(--ss-shadow-control)]">
      <div class="min-w-0">
        <Badge tone="info">Mode simulasi</Badge>
        <p class="mt-1.5 text-xs leading-relaxed text-[var(--ss-muted)]">
          Masuk ke akun Operator untuk mengelola data Rute dari server.
        </p>
      </div>
      {#if onNavigate}
        <Button size="sm" onclick={() => onNavigate("/masuk")} class="shrink-0">Masuk</Button>
      {/if}
    </div>
  {/if}

  <!-- Hero Banner dengan latar laut senja & kapal laut landing page -->
  <section
    class="relative overflow-hidden rounded-[22px] bg-[#0f3949] px-5 py-6 text-white shadow-[0_14px_32px_-12px_#123b4a55]"
    aria-label="Ringkasan Daftar Rute"
  >
    <img
      src="/images/hero-laut-senja.jpg"
      alt=""
      aria-hidden="true"
      class="pointer-events-none absolute inset-0 h-full w-full object-cover object-center opacity-70"
    />
    <img
      src="/images/kapal-cepat.png"
      alt=""
      aria-hidden="true"
      class="pointer-events-none absolute -right-4 bottom-3 w-[68%] max-w-[260px] object-contain opacity-65 drop-shadow-[0_10px_18px_rgba(6,22,34,0.45)]"
    />
    <div
      aria-hidden="true"
      class="pointer-events-none absolute inset-0 bg-[linear-gradient(105deg,#0c3140_0%,#0f3d4f_44%,rgba(14,57,73,0.68)_72%,rgba(14,57,73,0.38)_100%)]"
    ></div>

    <div class="relative z-10">
      <div class="inline-flex items-center gap-1.5 text-[11px] font-bold tracking-[0.09em] text-[#f4c27a] uppercase">
        <Icon name="compass" size={14} class="text-[#f4c27a]" />
        <span>Jalur Pelayaran</span>
      </div>

      <h1 class="mt-2.5 text-[28px] leading-[1.15] font-extrabold tracking-[-0.025em] text-white">
        Daftar Rute
      </h1>
      <p class="mt-2 max-w-[255px] text-[13.5px] leading-relaxed text-white/85">
        Gabungkan destinasi menjadi rute perjalanan beserta biaya tambahan alternatif.
      </p>

      <div class="mt-5 flex flex-wrap gap-2.5">
        <button
          type="button"
          onclick={openCreateModal}
          class="inline-flex min-h-[44px] flex-1 items-center justify-center gap-2 rounded-[13px] bg-[#f8bc5e] px-4 py-2.5 text-[13.5px] font-bold text-[#123b4a] shadow-[0_6px_16px_rgba(0,0,0,0.2)] transition active:scale-[0.98]"
        >
          <Icon name="plus" size={16} />
          <span>Tambah Rute</span>
        </button>

        {#if live}
          <button
            type="button"
            onclick={() => loadAll()}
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

  <!-- Daftar Rute Terdaftar -->
  <section class="space-y-3.5" aria-labelledby="mobile-routes-heading">
    <div>
      <h2 id="mobile-routes-heading" class="text-[22px] leading-tight font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]">
        Rute Terdaftar
      </h2>
      <p class="mt-1 text-[13px] text-[var(--ss-muted)]">
        Dipakai agen AI untuk memilih jalur alternatif saat cuaca buruk.
      </p>
    </div>

    <!-- Pencarian & Filter Destinasi -->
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
          placeholder="Cari nama rute"
          aria-label="Cari nama rute"
          class="min-h-[44px] w-full rounded-[13px] border border-[var(--ss-line)] bg-white pr-3 pl-10 text-[13.5px] text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/75 focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        />
      </div>

      <div class="relative shrink-0 max-w-[44%]">
        <select
          bind:value={destinationFilter}
          aria-label="Filter destinasi"
          class="min-h-[44px] w-full appearance-none truncate rounded-[13px] border border-[var(--ss-line)] bg-white py-2 pr-8 pl-3.5 text-[13.5px] font-bold text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        >
          <option value="all">Semua destinasi</option>
          {#each usedDestinations as dest (dest.id)}
            <option value={dest.id}>{dest.label}</option>
          {/each}
        </select>
        <Icon
          name="chevron-down"
          size={15}
          class="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-[var(--ss-coastal)]"
        />
      </div>
    </div>

    <!-- Daftar Kartu Rute -->
    {#if !live}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Daftar Rute akan tampil setelah Anda masuk.
      </div>
    {:else if loading}
      <div role="status" class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Memuat daftar Rute...
      </div>
    {:else if routesList.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-6 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Belum ada Rute terdaftar</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">
          Ketuk tombol Tambah Rute di atas untuk menyusun jalur perjalanan pertama.
        </p>
      </div>
    {:else if filteredMobileRoutes.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Tidak ada Rute yang cocok</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">Coba ubah kata kunci pencarian atau filter destinasi.</p>
      </div>
    {:else}
      <div class="space-y-3">
        {#each filteredMobileRoutes as route (route.id)}
          <article class="rounded-[18px] border border-[var(--ss-line)] bg-white p-4 shadow-[0_2px_10px_#123b4a0a]">
            <div class="flex items-start justify-between gap-2.5">
              <div class="flex min-w-0 items-center gap-3">
                <span class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-[#eef3f5] text-[var(--ss-coastal)]">
                  <Icon name="compass" size={20} />
                </span>
                <div class="min-w-0">
                  <h3 class="truncate text-[15px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {route.name}
                  </h3>
                  <p class="mt-0.5 text-[12.5px] text-[var(--ss-muted)]">
                    {route.destination_ids.length} destinasi terhubung
                  </p>
                </div>
              </div>

              <span
                class={[
                  "inline-flex shrink-0 items-center rounded-full px-2.5 py-1 text-[11.5px] font-semibold",
                  route.extra_cost > 0
                    ? "bg-[#fff4da] text-[#885311]"
                    : "bg-[#e5f4ef] text-[#176b73]",
                ]}
              >
                {route.extra_cost > 0 ? "Alternatif" : "Standar"}
              </span>
            </div>

            <div class="my-3.5 border-t border-[#edf2f4]"></div>

            <div class="flex items-start justify-between gap-3">
              <div class="min-w-0 flex-1">
                <p class="text-[12px] text-[var(--ss-muted)]">Destinasi</p>
                <div class="mt-1.5 flex flex-wrap gap-1.5">
                  {#each route.destination_ids as destId (destId)}
                    <span class="inline-flex items-center gap-1 rounded-full bg-[#eef3f5] px-2.5 py-0.5 text-[11.5px] font-semibold text-[var(--ss-coastal)]">
                      <Icon name="map-pin" size={11} class="text-[var(--ss-ocean)]" />
                      <span>{destinationMap.get(destId)?.name ?? destId.slice(0, 8)}</span>
                    </span>
                  {/each}
                </div>
              </div>

              <div class="shrink-0 text-right">
                <p class="text-[12px] text-[var(--ss-muted)]">Biaya tambahan</p>
                <p class="mt-0.5 text-[14px] font-extrabold text-[var(--ss-coastal)]">
                  {formatRupiah(route.extra_cost)}
                </p>
              </div>
            </div>

            <div class="mt-3.5 flex items-center gap-2 border-t border-[#f0f4f5] pt-3">
              <button
                type="button"
                onclick={() => openEditModal(route)}
                class="min-h-[36px] flex-1 rounded-[10px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
              >
                Ubah
              </button>
              {#if confirmingDeleteId === route.id}
                <button
                  type="button"
                  disabled={deletingId !== null}
                  onclick={() => handleDelete(route)}
                  class="min-h-[36px] rounded-[10px] bg-[#ad3737] px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-60"
                >
                  {deletingId === route.id ? "..." : "Yakin?"}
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
                  onclick={() => (confirmingDeleteId = route.id)}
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

<!-- Pop-up Modal Tambah / Ubah Rute untuk Mobile -->
<RouteFormDialog
  open={routeModalOpen}
  editing={editingId !== null}
  {live}
  {saving}
  {formError}
  {destinations}
  {selectedDestinationIds}
  bind:name
  bind:extraCost
  onToggleDestination={toggleDestination}
  {onNavigate}
  onClose={closeRouteModal}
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
