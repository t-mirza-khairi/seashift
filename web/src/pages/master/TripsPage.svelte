<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import Icon from "../../components/icons/DashboardIcon.svelte";
  import CsvImportCard from "../../components/master/CsvImportCard.svelte";
  import TripFormDialog from "../../components/master/TripFormDialog.svelte";
  import CsvImportDialog from "../../components/master/CsvImportDialog.svelte";
  import { ApiError } from "../../lib/api/client";
  import { formatRupiah, formatWib } from "../../lib/format";
  import {
    createTrip,
    deleteTrip,
    isoToWibLocalInput,
    listRoutes,
    listTrips,
    listVessels,
    TRIP_STATUS_LABELS,
    updateTrip,
    wibLocalInputToIso,
    type Route,
    type Trip,
    type TripStatus,
    type VendorCost,
    type Vessel,
  } from "../../lib/api/master";

  let {
    live = false,
    onNavigate,
    onOpenParticipants,
  }: {
    live?: boolean;
    onNavigate?: (path: string) => void;
    onOpenParticipants?: (tripId: string) => void;
  } = $props();

  let trips = $state<Trip[]>([]);
  let routesList = $state<Route[]>([]);
  let vessels = $state<Vessel[]>([]);

  let loading = $state(false);
  let saving = $state(false);
  let deletingId = $state<string | null>(null);
  let confirmingDeleteId = $state<string | null>(null);
  let editingId = $state<string | null>(null);

  let routeId = $state("");
  let vesselId = $state("");
  let departureLocal = $state("");
  let vendorCosts = $state<VendorCost[]>([]);

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  // State khusus tampilan mobile (filter, pencarian, dan pop-up modal).
  let searchQuery = $state("");
  let statusFilter = $state<"all" | TripStatus>("all");
  let tripModalOpen = $state(false);
  let csvModalOpen = $state(false);

  const routeMap = $derived(new Map(routesList.map((r) => [r.id, r])));
  const vesselMap = $derived(new Map(vessels.map((v) => [v.id, v])));

  const scheduledCount = $derived.by(() => {
    const now = Date.now();
    return trips.filter((t) => t.status === "scheduled" && Date.parse(t.departure_at) >= now).length;
  });

  const completedCount = $derived.by(() => {
    const now = Date.now();
    return trips.filter((t) => t.status === "scheduled" && Date.parse(t.departure_at) < now).length;
  });

  const filteredMobileTrips = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return trips.filter((trip) => {
      if (statusFilter !== "all" && trip.status !== statusFilter) return false;
      if (!q) return true;
      const routeName = (routeMap.get(trip.route_id)?.name ?? trip.route_id).toLowerCase();
      const vesselName = (vesselMap.get(trip.vessel_id)?.name ?? trip.vessel_id).toLowerCase();
      return routeName.includes(q) || vesselName.includes(q);
    });
  });

  const mobileDateFmt = new Intl.DateTimeFormat("id-ID", {
    timeZone: "Asia/Jakarta",
    weekday: "short",
    day: "numeric",
    month: "short",
    year: "numeric",
  });

  const mobileTimeFmt = new Intl.DateTimeFormat("id-ID", {
    timeZone: "Asia/Jakarta",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });

  function formatMobileDate(iso: string): string {
    const ms = Date.parse(iso);
    if (Number.isNaN(ms)) return "—";
    return mobileDateFmt.format(new Date(ms)).replace(/[\u00A0\u202F]/g, " ");
  }

  function formatMobileTime(iso: string): string {
    const ms = Date.parse(iso);
    if (Number.isNaN(ms)) return "—";
    const clock = mobileTimeFmt
      .format(new Date(ms))
      .replace(/[\u00A0\u202F]/g, " ")
      .replace(":", ".");
    return `${clock} WIB`;
  }

  function totalVendorCost(trip: Trip): number {
    return trip.vendor_costs.reduce((sum, item) => sum + item.amount, 0);
  }

  function statusTone(status: TripStatus): "info" | "warning" | "danger" {
    if (status === "postponed") return "warning";
    if (status === "cancelled") return "danger";
    return "info";
  }

  function mobileStatusClasses(status: TripStatus): { pill: string; dot: string } {
    if (status === "postponed") {
      return { pill: "bg-[#fff4da] text-[#885311]", dot: "bg-[#d99a26]" };
    }
    if (status === "cancelled") {
      return { pill: "bg-[#ffeded] text-[#a63737]", dot: "bg-[#c94c4c]" };
    }
    return { pill: "bg-[#e5f4ef] text-[#176b73]", dot: "bg-[#1f8a70]" };
  }

  async function loadAll(signal?: AbortSignal) {
    loading = true;
    listError = "";
    try {
      const [t, r, v] = await Promise.all([
        listTrips(signal),
        listRoutes(signal),
        listVessels(signal),
      ]);
      trips = t;
      routesList = r;
      vessels = v;
      if (!routeId && r.length > 0) routeId = r[0].id;
      if (!vesselId && v.length > 0) vesselId = v[0].id;
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      listError = err instanceof ApiError ? err.message : "Gagal memuat daftar Trip.";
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

  function addVendorCost() {
    vendorCosts = [...vendorCosts, { name: "", amount: 0, refundable: false }];
  }

  function removeVendorCost(index: number) {
    vendorCosts = vendorCosts.filter((_, i) => i !== index);
  }

  function resetForm() {
    editingId = null;
    routeId = routesList[0]?.id ?? "";
    vesselId = vessels[0]?.id ?? "";
    departureLocal = "";
    vendorCosts = [];
    formError = "";
  }

  function startEdit(trip: Trip) {
    editingId = trip.id;
    routeId = trip.route_id;
    vesselId = trip.vessel_id;
    departureLocal = isoToWibLocalInput(trip.departure_at);
    vendorCosts = trip.vendor_costs.map((c) => ({ ...c }));
    formError = "";
    feedback = "";
  }

  function openCreateModal() {
    resetForm();
    feedback = "";
    tripModalOpen = true;
  }

  function openEditModal(trip: Trip) {
    startEdit(trip);
    tripModalOpen = true;
  }

  function closeTripModal() {
    tripModalOpen = false;
    if (editingId) resetForm();
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!live || saving) return;

    saving = true;
    formError = "";
    feedback = "";
    const payload = {
      route_id: routeId,
      vessel_id: vesselId,
      departure_at: wibLocalInputToIso(departureLocal),
      vendor_costs: vendorCosts.map((c) => ({
        name: c.name.trim(),
        amount: Number(c.amount),
        refundable: Boolean(c.refundable),
      })),
    };

    try {
      if (editingId) {
        const updated = await updateTrip(editingId, payload);
        trips = trips.map((t) => (t.id === updated.id ? updated : t));
        feedback = "Trip berhasil diperbarui.";
      } else {
        const created = await createTrip(payload);
        trips = [...trips, created].sort((a, b) => a.departure_at.localeCompare(b.departure_at));
        feedback = "Trip baru berhasil ditambahkan.";
      }
      resetForm();
      tripModalOpen = false;
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan Trip.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(trip: Trip) {
    if (!live || deletingId) return;
    deletingId = trip.id;
    confirmingDeleteId = null;
    listError = "";
    feedback = "";
    try {
      await deleteTrip(trip.id);
      trips = trips.filter((t) => t.id !== trip.id);
      if (editingId === trip.id) resetForm();
      feedback = "Trip telah dihapus.";
    } catch (err) {
      listError = err instanceof ApiError ? err.message : "Gagal menghapus Trip.";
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
          Masuk ke akun Operator untuk mengelola jadwal Trip dan impor CSV.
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
    aria-label="Ringkasan Daftar Trip"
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
        <span>Operasional Penyeberangan</span>
      </div>

      <h1 class="mt-2.5 text-[28px] leading-[1.15] font-extrabold tracking-[-0.025em] text-white">
        Daftar Trip
      </h1>
      <p class="mt-2 max-w-[235px] text-[13.5px] leading-relaxed text-white/85">
        Kelola jadwal kapal dan peserta penyeberangan.
      </p>

      <div class="mt-5 grid grid-cols-2 gap-2.5">
        <button
          type="button"
          onclick={openCreateModal}
          class="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-[13px] bg-[#f8bc5e] px-3.5 py-2.5 text-[13.5px] font-bold text-[#123b4a] shadow-[0_6px_16px_rgba(0,0,0,0.2)] transition active:scale-[0.98]"
        >
          <Icon name="plus" size={16} />
          <span>Tambah Trip</span>
        </button>

        <button
          type="button"
          onclick={() => (csvModalOpen = true)}
          class="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-[13px] border border-white/40 bg-[#123b4a]/65 px-3.5 py-2.5 text-[13.5px] font-semibold text-white backdrop-blur-[2px] transition active:scale-[0.98]"
        >
          <Icon name="upload" size={16} />
          <span>Impor CSV</span>
        </button>
      </div>
    </div>
  </section>

  <!-- 3 Kartu Statistik -->
  <section class="grid grid-cols-3 gap-2.5" aria-label="Ringkasan jumlah trip">
    <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-3.5 shadow-[var(--ss-shadow-control)]">
      <span class="inline-flex h-9 w-9 items-center justify-center rounded-xl bg-[#edf3f5] text-[var(--ss-coastal)]">
        <Icon name="ship" size={18} />
      </span>
      <p class="mt-3 text-[24px] leading-none font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]">
        {trips.length}
      </p>
      <p class="mt-1.5 text-[12px] font-medium text-[var(--ss-muted)]">Total trip</p>
    </div>

    <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-3.5 shadow-[var(--ss-shadow-control)]">
      <span class="inline-flex h-9 w-9 items-center justify-center rounded-xl bg-[#fcf0e2] text-[#a8621d]">
        <Icon name="calendar" size={18} />
      </span>
      <p class="mt-3 text-[24px] leading-none font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]">
        {scheduledCount}
      </p>
      <p class="mt-1.5 text-[12px] font-medium text-[var(--ss-muted)]">Terjadwal</p>
    </div>

    <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-3.5 shadow-[var(--ss-shadow-control)]">
      <span class="inline-flex h-9 w-9 items-center justify-center rounded-xl bg-[#e8f5ec] text-[#27845a]">
        <Icon name="check" size={18} />
      </span>
      <p class="mt-3 text-[24px] leading-none font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]">
        {completedCount}
      </p>
      <p class="mt-1.5 text-[12px] font-medium text-[var(--ss-muted)]">Selesai</p>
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

  <!-- Jadwal Keberangkatan -->
  <section class="space-y-3.5" aria-labelledby="mobile-schedule-heading">
    <div class="flex items-start justify-between gap-3">
      <div>
        <h2 id="mobile-schedule-heading" class="text-[22px] leading-tight font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]">
          Jadwal Keberangkatan
        </h2>
        <p class="mt-1 text-[13px] text-[var(--ss-muted)]">Semua waktu ditampilkan dalam WIB.</p>
      </div>
      {#if live}
        <button
          type="button"
          onclick={() => loadAll()}
          disabled={loading}
          class="mt-0.5 shrink-0 rounded-xl border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] shadow-[var(--ss-shadow-control)] disabled:opacity-60"
        >
          {loading ? "Memuat..." : "Muat ulang"}
        </button>
      {/if}
    </div>

    <!-- Pencarian & Filter Status -->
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
          placeholder="Cari rute atau kapal"
          aria-label="Cari rute atau kapal"
          class="min-h-[44px] w-full rounded-[13px] border border-[var(--ss-line)] bg-white pr-3 pl-10 text-[13.5px] text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/75 focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        />
      </div>

      <div class="relative shrink-0">
        <select
          bind:value={statusFilter}
          aria-label="Filter status trip"
          class="min-h-[44px] appearance-none rounded-[13px] border border-[var(--ss-line)] bg-white py-2 pr-8 pl-3.5 text-[13.5px] font-bold text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        >
          <option value="all">Semua status</option>
          <option value="scheduled">Terjadwal</option>
          <option value="postponed">Ditunda</option>
          <option value="cancelled">Dibatalkan</option>
        </select>
        <Icon
          name="chevron-down"
          size={15}
          class="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-[var(--ss-coastal)]"
        />
      </div>
    </div>

    <!-- Daftar Kartu Trip -->
    {#if !live}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Daftar Trip dari server akan tampil setelah Anda masuk.
      </div>
    {:else if loading}
      <div role="status" class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Memuat daftar Trip...
      </div>
    {:else if trips.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-6 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Belum ada Trip terjadwal</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">
          Ketuk tombol Tambah Trip atau Impor CSV di atas untuk mulai menjadwalkan keberangkatan.
        </p>
      </div>
    {:else if filteredMobileTrips.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Tidak ada Trip yang cocok</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">Coba ubah kata kunci pencarian atau filter status.</p>
      </div>
    {:else}
      <div class="space-y-3">
        {#each filteredMobileTrips as trip (trip.id)}
          <article class="rounded-[18px] border border-[var(--ss-line)] bg-white p-4 shadow-[0_2px_10px_#123b4a0a]">
            <div class="flex items-start justify-between gap-2.5">
              <div class="flex min-w-0 items-center gap-3">
                <span class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-[#eef3f5] text-[var(--ss-coastal)]">
                  <Icon name="ship" size={20} />
                </span>
                <div class="min-w-0">
                  <h3 class="truncate text-[15px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {routeMap.get(trip.route_id)?.name ?? trip.route_id.slice(0, 8)}
                  </h3>
                  <p class="mt-0.5 truncate text-[13px] text-[var(--ss-muted)]">
                    {vesselMap.get(trip.vessel_id)?.name ?? trip.vessel_id.slice(0, 8)}
                  </p>
                </div>
              </div>

              <span class={["inline-flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-1 text-[11.5px] font-semibold", mobileStatusClasses(trip.status).pill]}>
                <span class={["h-1.5 w-1.5 rounded-full", mobileStatusClasses(trip.status).dot]} aria-hidden="true"></span>
                {TRIP_STATUS_LABELS[trip.status] ?? trip.status}
              </span>
            </div>

            <div class="my-3.5 border-t border-[#edf2f4]"></div>

            <div class="flex items-start justify-between gap-3">
              <div class="flex items-start gap-2.5">
                <Icon name="calendar" size={16} class="mt-0.5 text-[var(--ss-muted)]" />
                <div>
                  <p class="text-[13.5px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {formatMobileDate(trip.departure_at)}
                  </p>
                  <p class="mt-0.5 text-[12.5px] text-[var(--ss-muted)]">
                    {formatMobileTime(trip.departure_at)}
                  </p>
                </div>
              </div>

              <div class="shrink-0 text-right">
                <p class="text-[12px] text-[var(--ss-muted)]">Biaya vendor</p>
                <p class="mt-0.5 text-[14px] font-extrabold text-[var(--ss-coastal)]">
                  {#if trip.vendor_costs.length === 0}
                    —
                  {:else}
                    {formatRupiah(totalVendorCost(trip)).replace("Rp", "Rp ")}
                  {/if}
                </p>
              </div>
            </div>

            <div class="mt-3.5 flex items-center gap-2 border-t border-[#f0f4f5] pt-3">
              {#if onOpenParticipants}
                <button
                  type="button"
                  onclick={() => onOpenParticipants(trip.id)}
                  class="min-h-[36px] flex-1 rounded-[10px] bg-[#e9f5f2] px-3 py-1.5 text-xs font-semibold text-[var(--ss-ocean)] transition active:scale-[0.98]"
                >
                  Peserta
                </button>
              {/if}
              <button
                type="button"
                onclick={() => openEditModal(trip)}
                class="min-h-[36px] flex-1 rounded-[10px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
              >
                Ubah
              </button>
              {#if confirmingDeleteId === trip.id}
                <button
                  type="button"
                  disabled={deletingId !== null}
                  onclick={() => handleDelete(trip)}
                  class="min-h-[36px] rounded-[10px] bg-[#ad3737] px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-60"
                >
                  {deletingId === trip.id ? "..." : "Yakin?"}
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
                  onclick={() => (confirmingDeleteId = trip.id)}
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

<!-- Pop-up Modals untuk Mobile -->
<TripFormDialog
  open={tripModalOpen}
  editing={editingId !== null}
  {live}
  {saving}
  {formError}
  {routesList}
  {vessels}
  bind:routeId
  bind:vesselId
  bind:departureLocal
  bind:vendorCosts
  onClose={closeTripModal}
  onSubmit={handleSubmit}
  onAddVendorCost={addVendorCost}
  onRemoveVendorCost={removeVendorCost}
/>

<CsvImportDialog
  open={csvModalOpen}
  {live}
  onClose={() => (csvModalOpen = false)}
  onImported={() => loadAll()}
/>

<!-- ======================== TAMPILAN TABLET & WEB (>= 768px) ======================== -->
<div class="hidden grid-cols-1 gap-5 md:grid">
  {#if !live}
    <Card>
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <Badge tone="info">Mode simulasi</Badge>
          <p class="mt-2 text-sm text-[var(--ss-muted)]">
            Masuk ke akun Operator untuk mengelola jadwal Trip dan mengimpor CSV langsung ke server.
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
          {editingId ? "Ubah Jadwal Trip" : "Tambah Trip Baru"}
        </h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">
          Waktu keberangkatan menggunakan zona WIB dan Biaya Vendor dipakai agen untuk Simulasi Kas.
        </p>
      </div>
      {#if editingId}
        <Button size="sm" variant="ghost" onclick={resetForm}>Batal ubah</Button>
      {/if}
    </div>

    <form onsubmit={handleSubmit} class="mt-4 space-y-4" novalidate>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <div>
          <label for="trip-route" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Rute
          </label>
          <select
            id="trip-route"
            bind:value={routeId}
            disabled={!live || saving || routesList.length === 0}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          >
            {#if routesList.length === 0}
              <option value="">Belum ada Rute</option>
            {:else}
              {#each routesList as route (route.id)}
                <option value={route.id}>{route.name}</option>
              {/each}
            {/if}
          </select>
        </div>

        <div>
          <label for="trip-vessel" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Kapal
          </label>
          <select
            id="trip-vessel"
            bind:value={vesselId}
            disabled={!live || saving || vessels.length === 0}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          >
            {#if vessels.length === 0}
              <option value="">Belum ada Kapal</option>
            {:else}
              {#each vessels as vessel (vessel.id)}
                <option value={vessel.id}>{vessel.name} ({vessel.capacity} org)</option>
              {/each}
            {/if}
          </select>
        </div>

        <div>
          <label for="trip-departure" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Waktu Berangkat (WIB)
          </label>
          <input
            id="trip-departure"
            type="datetime-local"
            bind:value={departureLocal}
            disabled={!live || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>
      </div>

      <div class="rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-[var(--ss-warm)] p-3.5">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 class="text-xs font-bold text-[var(--ss-coastal)]">Biaya Vendor (opsional)</h3>
            <p class="text-[11px] text-[var(--ss-muted)]">
              Catat biaya katering, BBM, atau sewa alat yang tidak/bisa dikembalikan bila Trip batal.
            </p>
          </div>
          <Button size="sm" variant="secondary" onclick={addVendorCost} disabled={!live || saving}>
            Tambah Biaya Vendor
          </Button>
        </div>

        {#if vendorCosts.length > 0}
          <div class="mt-3 space-y-2.5">
            {#each vendorCosts as cost, idx (idx)}
              <div class="grid grid-cols-1 items-center gap-2 rounded-lg border border-[var(--ss-line)] bg-white p-2.5 sm:grid-cols-[1fr_150px_auto_auto]">
                <input
                  type="text"
                  bind:value={cost.name}
                  placeholder="Nama biaya (mis. Katering)"
                  aria-label="Nama biaya vendor"
                  disabled={!live || saving}
                  class="rounded-lg border border-[var(--ss-line)] px-2.5 py-1.5 text-xs text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none"
                />
                <input
                  type="number"
                  min="0"
                  step="1000"
                  bind:value={cost.amount}
                  placeholder="Nominal (Rp)"
                  aria-label="Nominal biaya vendor"
                  disabled={!live || saving}
                  class="rounded-lg border border-[var(--ss-line)] px-2.5 py-1.5 text-xs text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none"
                />
                <label class="inline-flex items-center gap-1.5 text-xs text-[var(--ss-coastal)]">
                  <input
                    type="checkbox"
                    bind:checked={cost.refundable}
                    disabled={!live || saving}
                    class="accent-[var(--ss-ocean)]"
                  />
                  <span>Refundable</span>
                </label>
                <Button size="sm" variant="ghost" onclick={() => removeVendorCost(idx)} disabled={saving}>
                  Hapus
                </Button>
              </div>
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
          {editingId ? "Simpan Perubahan" : "Tambah Trip"}
        </Button>
        {#if editingId}
          <Button variant="secondary" onclick={resetForm} disabled={saving}>Batal</Button>
        {/if}
      </div>
    </form>
  </Card>

  <CsvImportCard kind="trips" {live} onImported={() => loadAll()} />

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-base font-bold text-[var(--ss-coastal)]">Daftar Trip</h2>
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
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Daftar Trip dari server akan tampil setelah Anda masuk.</p>
    {:else if loading}
      <p role="status" class="mt-3 text-sm text-[var(--ss-muted)]">Memuat daftar Trip...</p>
    {:else if trips.length === 0}
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Belum ada Trip terjadwal.</p>
    {:else}
      <div class="mt-4 overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="border-b border-[var(--ss-line)] text-xs text-[var(--ss-muted)]">
            <tr>
              <th class="pb-2.5 pr-4 font-semibold">Rute & Kapal</th>
              <th class="pb-2.5 pr-4 font-semibold">Berangkat</th>
              <th class="pb-2.5 pr-4 font-semibold">Status</th>
              <th class="pb-2.5 pr-4 font-semibold">Biaya Vendor</th>
              <th class="pb-2.5 text-right font-semibold">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--ss-line)]">
            {#each trips as trip (trip.id)}
              <tr>
                <td class="py-3 pr-4">
                  <div class="font-semibold text-[var(--ss-coastal)]">
                    {routeMap.get(trip.route_id)?.name ?? trip.route_id.slice(0, 8)}
                  </div>
                  <div class="text-xs text-[var(--ss-muted)]">
                    {vesselMap.get(trip.vessel_id)?.name ?? trip.vessel_id.slice(0, 8)}
                  </div>
                </td>
                <td class="py-3 pr-4 text-[var(--ss-coastal)]">{formatWib(trip.departure_at)}</td>
                <td class="py-3 pr-4">
                  <Badge tone={statusTone(trip.status)}>{TRIP_STATUS_LABELS[trip.status] ?? trip.status}</Badge>
                </td>
                <td class="py-3 pr-4 text-xs text-[var(--ss-muted)]">
                  {#if trip.vendor_costs.length === 0}
                    —
                  {:else}
                    {trip.vendor_costs.length} item · {formatRupiah(trip.vendor_costs.reduce((sum, item) => sum + item.amount, 0))}
                  {/if}
                </td>
                <td class="py-3 text-right">
                  <div class="inline-flex flex-wrap justify-end gap-2">
                    {#if onOpenParticipants}
                      <Button size="sm" variant="ghost" onclick={() => onOpenParticipants(trip.id)}>
                        Peserta
                      </Button>
                    {/if}
                    <Button size="sm" variant="secondary" onclick={() => startEdit(trip)}>
                      Ubah
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      loading={deletingId === trip.id}
                      disabled={deletingId !== null}
                      onclick={() => handleDelete(trip)}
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
