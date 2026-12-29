<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import Icon from "../../components/icons/DashboardIcon.svelte";
  import ConfirmDeleteDialog from "../../components/ui/ConfirmDeleteDialog.svelte";
  import TripFormDialog from "../../components/master/TripFormDialog.svelte";
  import CsvImportDialog from "../../components/master/CsvImportDialog.svelte";
  import { ApiError } from "../../lib/api/client";
  import { caseStatusGlyph, caseStatusLabel, caseStatusTone } from "../../lib/caseLabels";
  import { follow, routes } from "../../lib/config/navigation";
  import { formatRupiah, formatWib } from "../../lib/format";
  import { loadActiveCases, loadParticipantCounts, type ActiveCase } from "../../lib/tripList";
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
    onChanged,
  }: {
    live?: boolean;
    onNavigate?: (path: string) => void;
    onOpenParticipants?: (tripId: string) => void;
    /** Dipanggil setelah Trip berubah, supaya halaman detail Trip ikut mutakhir. */
    onChanged?: () => void;
  } = $props();

  let trips = $state<Trip[]>([]);
  let routesList = $state<Route[]>([]);
  let vessels = $state<Vessel[]>([]);
  let participantCounts = $state<Record<string, number>>({});
  let activeCases = $state<Record<string, ActiveCase>>({});

  let loading = $state(false);
  let saving = $state(false);
  let deletingId = $state<string | null>(null);
  let pendingDelete = $state<Trip | null>(null);
  let editingId = $state<string | null>(null);

  let routeId = $state("");
  let vesselId = $state("");
  let departureLocal = $state("");
  let vendorCosts = $state<VendorCost[]>([]);
  // Isian Trip baru yang belum disimpan, disisihkan selama Trip lain diubah.
  let createDraft: { routeId: string; vesselId: string; departureLocal: string; vendorCosts: VendorCost[] } | null = null;

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  // Filter, pencarian, dan dialog, dipakai di mobile dan desktop.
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

  const filteredTrips = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return trips.filter((trip) => {
      if (statusFilter !== "all" && trip.status !== statusFilter) return false;
      if (!q) return true;
      return routeName(trip).toLowerCase().includes(q) || vesselName(trip).toLowerCase().includes(q);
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

  function routeName(trip: Trip): string {
    return routeMap.get(trip.route_id)?.name ?? trip.route_id.slice(0, 8);
  }

  function vesselName(trip: Trip): string {
    return vesselMap.get(trip.vessel_id)?.name ?? trip.vessel_id.slice(0, 8);
  }

  /** Nama lengkap Trip untuk pembaca layar, karena satu Rute bisa punya banyak Trip. */
  function tripLabel(trip: Trip): string {
    return `Trip ${routeName(trip)}, ${formatWib(trip.departure_at)}`;
  }

  function participantLabel(trip: Trip): string {
    return `${participantCounts[trip.id] ?? "—"} Peserta`;
  }

  // Peserta dan Kasus merujuk Trip lewat foreign key, jadi server menolak penghapusannya.
  const deleteBlocker = $derived.by(() => {
    if (!pendingDelete) return "";
    const count = participantCounts[pendingDelete.id] ?? 0;
    const reasons = [
      count > 0 ? `masih punya ${count} Peserta` : "",
      activeCases[pendingDelete.id] ? "sedang ditangani di Kasus aktif" : "",
    ].filter(Boolean);
    return reasons.length > 0 ? `Trip ini ${reasons.join(" dan ")}, jadi tidak bisa dihapus.` : "";
  });

  const deleteDescription = $derived.by(() => {
    if (deleteBlocker) return deleteBlocker;
    const permanent = "Jadwal Trip ini akan dihapus secara permanen. Tindakan ini tidak dapat dibatalkan.";
    return pendingDelete && participantCounts[pendingDelete.id] === undefined
      ? `Jumlah Peserta belum termuat. Trip yang masih punya Peserta tidak bisa dihapus. ${permanent}`
      : permanent;
  });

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

  // Data pelengkap: bila gagal, daftar Trip tetap tampil.
  function loadRelated(tripIds: string[], signal?: AbortSignal) {
    void loadParticipantCounts(tripIds, signal).then((counts) => {
      if (!signal?.aborted) participantCounts = { ...participantCounts, ...counts };
    });
    loadActiveCases(signal).then(
      ({ byTrip, incomplete }) => {
        if (signal?.aborted) return;
        activeCases = byTrip;
        if (incomplete) listError = "Sebagian Kasus gagal dimuat, jadi badge Kasus mungkin belum lengkap. Coba muat ulang.";
      },
      () => {
        if (!signal?.aborted) listError = "Status Kasus gagal dimuat. Coba muat ulang.";
      },
    );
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
      loadRelated(t.map((trip) => trip.id), signal);
      if (!routeId && r.length > 0) routeId = r[0].id;
      if (!vesselId && v.length > 0) vesselId = v[0].id;
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      listError = err instanceof ApiError ? err.message : "Gagal memuat daftar Trip.";
    } finally {
      loading = false;
    }
  }

  function reload() {
    void loadAll();
    onChanged?.();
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

  function openCreateModal() {
    feedback = "";
    tripModalOpen = true;
  }

  function openEditModal(trip: Trip) {
    createDraft = { routeId, vesselId, departureLocal, vendorCosts };
    editingId = trip.id;
    routeId = trip.route_id;
    vesselId = trip.vessel_id;
    departureLocal = isoToWibLocalInput(trip.departure_at);
    vendorCosts = trip.vendor_costs.map((c) => ({ ...c }));
    feedback = "";
    tripModalOpen = true;
  }

  // Tutup tanpa menghapus isian Trip baru. Hanya "Batal" dan simpan yang mengosongkannya.
  function closeTripModal() {
    tripModalOpen = false;
    formError = "";
    if (!editingId) return;
    resetForm();
    if (createDraft) ({ routeId, vesselId, departureLocal, vendorCosts } = createDraft);
    createDraft = null;
  }

  function cancelTripForm() {
    if (!editingId) resetForm();
    closeTripModal();
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!live || saving) return;

    formError = "";
    if (!routeId || !vesselId) {
      formError = "Trip butuh Rute dan Kapal. Tambahkan dulu di halaman Rute dan Kapal.";
      return;
    }

    saving = true;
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
        trips = trips
          .map((t) => (t.id === updated.id ? updated : t))
          .sort((a, b) => a.departure_at.localeCompare(b.departure_at));
        feedback = "Trip berhasil diperbarui.";
      } else {
        const created = await createTrip(payload);
        participantCounts[created.id] = 0;
        trips = [...trips, created].sort((a, b) => a.departure_at.localeCompare(b.departure_at));
        feedback = "Trip baru berhasil ditambahkan.";
      }
      if (!editingId) resetForm();
      closeTripModal();
      onChanged?.();
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan Trip.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(trip: Trip) {
    if (!live || deletingId) return;
    deletingId = trip.id;
    listError = "";
    feedback = "";
    try {
      await deleteTrip(trip.id);
      trips = trips.filter((t) => t.id !== trip.id);
      feedback = "Trip telah dihapus.";
      onChanged?.();
    } catch (err) {
      listError = err instanceof ApiError ? err.message : "Gagal menghapus Trip.";
    } finally {
      deletingId = null;
      pendingDelete = null;
    }
  }
</script>

<!-- Selalu terpasang, supaya pembaca layar mengumumkan perubahan isinya. -->
<p role="status" class="sr-only">{feedback}</p>

<!-- Menempel di bawah topbar, supaya tetap terlihat saat baris yang diubah ada di bawah. -->
{#snippet messages()}
  {#if feedback || listError}
    <div class="sticky top-[78px] z-10 space-y-2">
      {#if feedback}
        <div class="flex items-center justify-between gap-3 rounded-xl border border-[#48A9A6] bg-[#D5E9E3] py-1.5 pr-1.5 pl-3.5 text-sm font-medium text-[var(--ss-coastal)]">
          <p>{feedback}</p>
          <button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg" aria-label="Tutup pesan" onclick={() => (feedback = "")}>
            <Icon name="close" size={16} />
          </button>
        </div>
      {/if}
      {#if listError}
        <div class="flex items-center justify-between gap-3 rounded-xl border border-red-200 bg-red-50 py-1.5 pr-1.5 pl-3.5 text-sm font-medium text-red-700">
          <p role="alert">{listError}</p>
          <button type="button" class="grid size-9 shrink-0 place-items-center rounded-lg" aria-label="Tutup pesan gagal" onclick={() => (listError = "")}>
            <Icon name="close" size={16} />
          </button>
        </div>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet tripLink(trip: Trip)}
  <a
    href={`${routes["daftar-trip"]}/${trip.id}`}
    onclick={(event) => follow(event, (path) => onNavigate?.(path))}
    class="underline-offset-4 hover:text-[var(--ss-ocean)] hover:underline"
  >
    {routeName(trip)}
  </a>
{/snippet}

{#snippet caseBadge(trip: Trip, activeCase: ActiveCase | undefined)}
  {#if activeCase}
    <a
      href={`${routes["pusat-ai"]}/${activeCase.id}`}
      onclick={(event) => follow(event, (path) => onNavigate?.(path))}
      aria-label={`Kasus: ${caseStatusLabel(activeCase.status)}. Buka Kasus untuk ${tripLabel(trip)}`}
      class="inline-flex rounded-full py-1"
    >
      <Badge tone={caseStatusTone(activeCase.status)} glyph={caseStatusGlyph(activeCase.status)}>
        Kasus: {caseStatusLabel(activeCase.status)}
      </Badge>
    </a>
  {/if}
{/snippet}

{#snippet filters()}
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
{/snippet}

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
          disabled={loading}
          class="disabled:opacity-60 inline-flex min-h-[44px] items-center justify-center gap-2 rounded-[13px] bg-[#f8bc5e] px-3.5 py-2.5 text-[13.5px] font-bold text-[#123b4a] shadow-[0_6px_16px_rgba(0,0,0,0.2)] transition active:scale-[0.98]"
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

  {@render messages()}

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
          onclick={reload}
          disabled={loading}
          class="mt-0.5 shrink-0 rounded-xl border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] shadow-[var(--ss-shadow-control)] disabled:opacity-60"
        >
          {loading ? "Memuat..." : "Muat ulang"}
        </button>
      {/if}
    </div>

    <!-- Pencarian & Filter Status -->
    {@render filters()}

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
    {:else if filteredTrips.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Tidak ada Trip yang cocok</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">Coba ubah kata kunci pencarian atau filter status.</p>
      </div>
    {:else}
      <div class="space-y-3">
        {#each filteredTrips as trip (trip.id)}
          <article class="rounded-[18px] border border-[var(--ss-line)] bg-white p-4 shadow-[0_2px_10px_#123b4a0a]">
            <div class="flex items-start justify-between gap-2.5">
              <div class="flex min-w-0 items-center gap-3">
                <span class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-[#eef3f5] text-[var(--ss-coastal)]">
                  <Icon name="ship" size={20} />
                </span>
                <div class="min-w-0">
                  <h3 class="truncate text-[15px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {@render tripLink(trip)}
                  </h3>
                  <p class="mt-0.5 truncate text-[13px] text-[var(--ss-muted)]">
                    {vesselName(trip)}
                  </p>
                </div>
              </div>

              <span class={["inline-flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-1 text-[11.5px] font-semibold", mobileStatusClasses(trip.status).pill]}>
                <span class={["h-1.5 w-1.5 rounded-full", mobileStatusClasses(trip.status).dot]} aria-hidden="true"></span>
                {TRIP_STATUS_LABELS[trip.status] ?? trip.status}
              </span>
            </div>

            {#if activeCases[trip.id]}
              <div class="mt-2.5">{@render caseBadge(trip, activeCases[trip.id])}</div>
            {/if}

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
                  aria-label={`${participantLabel(trip)}, buka daftar Peserta ${tripLabel(trip)}`}
                  class="min-h-[36px] flex-1 rounded-[10px] bg-[#e9f5f2] px-3 py-1.5 text-xs font-semibold text-[var(--ss-ocean)] transition active:scale-[0.98]"
                >
                  {participantLabel(trip)}
                </button>
              {:else}
                <span class="flex-1 text-xs text-[var(--ss-muted)]">{participantLabel(trip)}</span>
              {/if}
              <button
                type="button"
                onclick={() => openEditModal(trip)}
                aria-label={`Ubah ${tripLabel(trip)}`}
                class="min-h-[36px] flex-1 rounded-[10px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
              >
                Ubah
              </button>
              <button
                type="button"
                disabled={deletingId !== null}
                onclick={() => (pendingDelete = trip)}
                aria-label={`Hapus ${tripLabel(trip)}`}
                class="min-h-[36px] rounded-[10px] px-3 py-1.5 text-xs font-semibold text-[#a63737] transition active:scale-[0.98] disabled:opacity-60"
              >
                Hapus
              </button>
            </div>
          </article>
        {/each}
      </div>
    {/if}
  </section>
</div>

<!-- Dialog untuk mobile dan desktop -->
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
  onCancel={cancelTripForm}
  onSubmit={handleSubmit}
  onAddVendorCost={addVendorCost}
  onRemoveVendorCost={removeVendorCost}
/>

<CsvImportDialog
  open={csvModalOpen}
  {live}
  onClose={() => (csvModalOpen = false)}
  onImported={reload}
/>

<ConfirmDeleteDialog
  open={pendingDelete !== null}
  title={deleteBlocker ? "Trip belum bisa dihapus" : "Hapus Trip?"}
  itemLabel="Trip"
  itemName={pendingDelete ? routeName(pendingDelete) : ""}
  itemDetail={pendingDelete
    ? `${vesselName(pendingDelete)} · ${formatWib(pendingDelete.departure_at)}`
    : ""}
  description={deleteDescription}
  blocked={deleteBlocker !== ""}
  loading={deletingId !== null}
  onClose={() => (pendingDelete = null)}
  onConfirm={() => {
    if (pendingDelete) void handleDelete(pendingDelete);
  }}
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

  {@render messages()}

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 class="text-base font-bold text-[var(--ss-coastal)]">Jadwal Keberangkatan</h2>
        <p class="mt-0.5 text-sm text-[var(--ss-muted)]">Semua waktu ditampilkan dalam WIB.</p>
      </div>
      <div class="flex flex-wrap gap-2">
        {#if live}
          <Button variant="ghost" onclick={reload} disabled={loading}>Muat ulang</Button>
        {/if}
        <Button variant="secondary" onclick={() => (csvModalOpen = true)}>
          <Icon name="upload" size={16} />Impor CSV
        </Button>
        <Button onclick={openCreateModal} disabled={loading}>
          <Icon name="plus" size={16} />Tambah Trip
        </Button>
      </div>
    </div>

    <div class="mt-4 max-w-xl">{@render filters()}</div>

    {#if !live}
      <p class="mt-4 text-sm text-[var(--ss-muted)]">Daftar Trip dari server akan tampil setelah Anda masuk.</p>
    {:else if loading}
      <p role="status" class="mt-4 text-sm text-[var(--ss-muted)]">Memuat daftar Trip...</p>
    {:else if trips.length === 0}
      <p class="mt-4 text-sm text-[var(--ss-muted)]">Belum ada Trip. Pakai Tambah Trip atau Impor CSV untuk mulai.</p>
    {:else if filteredTrips.length === 0}
      <p class="mt-4 text-sm text-[var(--ss-muted)]">Tidak ada Trip yang cocok. Ubah kata kunci atau filter status.</p>
    {:else}
      <div class="mt-4 overflow-x-auto">
        <table class="w-full text-left text-sm" aria-label="Jadwal keberangkatan Trip">
          <thead class="border-b border-[var(--ss-line)] text-xs text-[var(--ss-muted)]">
            <tr>
              <th class="pb-2.5 pr-4 font-semibold">Rute & Kapal</th>
              <th class="pb-2.5 pr-4 font-semibold">Berangkat</th>
              <th class="pb-2.5 pr-4 font-semibold">Status</th>
              <th class="pb-2.5 pr-4 font-semibold">Peserta</th>
              <th class="pb-2.5 pr-4 font-semibold">Biaya Vendor</th>
              <th class="pb-2.5 text-right font-semibold">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--ss-line)]">
            {#each filteredTrips as trip (trip.id)}
              <tr>
                <td class="py-3 pr-4">
                  <div class="font-semibold text-[var(--ss-coastal)]">{@render tripLink(trip)}</div>
                  <div class="text-xs text-[var(--ss-muted)]">{vesselName(trip)}</div>
                </td>
                <td class="py-3 pr-4 whitespace-nowrap text-[var(--ss-coastal)]">{formatWib(trip.departure_at)}</td>
                <td class="py-3 pr-4">
                  <div class="flex flex-wrap items-center gap-x-2">
                    <Badge tone={statusTone(trip.status)}>{TRIP_STATUS_LABELS[trip.status] ?? trip.status}</Badge>
                    {@render caseBadge(trip, activeCases[trip.id])}
                  </div>
                </td>
                <td class="py-3 pr-4 whitespace-nowrap">
                  {#if onOpenParticipants}
                    <button
                      type="button"
                      onclick={() => onOpenParticipants(trip.id)}
                      aria-label={`${participantLabel(trip)}, buka daftar Peserta ${tripLabel(trip)}`}
                      class="min-h-[34px] cursor-pointer font-semibold text-[var(--ss-ocean)] underline-offset-4 hover:underline"
                    >
                      {participantLabel(trip)}
                    </button>
                  {:else}
                    {participantLabel(trip)}
                  {/if}
                </td>
                <td class="py-3 pr-4 text-xs text-[var(--ss-muted)]">
                  {#if trip.vendor_costs.length === 0}
                    —
                  {:else}
                    {trip.vendor_costs.length} item · {formatRupiah(totalVendorCost(trip))}
                  {/if}
                </td>
                <td class="py-3 text-right">
                  <div class="inline-flex justify-end gap-1">
                    <Button size="sm" variant="secondary" aria-label={`Ubah ${tripLabel(trip)}`} onclick={() => openEditModal(trip)}>
                      Ubah
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      class="text-[#a63737] hover:bg-[#ffeded]"
                      aria-label={`Hapus ${tripLabel(trip)}`}
                      loading={deletingId === trip.id}
                      disabled={deletingId !== null}
                      onclick={() => (pendingDelete = trip)}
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
