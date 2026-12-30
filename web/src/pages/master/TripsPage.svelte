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
  import { formatRupiah, formatTripDate, formatTripTime, formatWib } from "../../lib/format";
  import {
    isTripCompleted,
    loadActiveCases,
    loadParticipantCounts,
    matchesTripSearch,
    sortTripsForSchedule,
    type ActiveCase,
  } from "../../lib/tripList";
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
  let casesComplete = $state(false);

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
  let caseOnly = $state(false);
  let mobileTab = $state<"all" | "scheduled" | "cases" | "completed" | "postponed" | "cancelled">("all");
  let expandedTripId = $state<string | null>(null);
  let vendorDetailTrip = $state<Trip | null>(null);
  let tripModalOpen = $state(false);
  let csvModalOpen = $state(false);

  const routeMap = $derived(new Map(routesList.map((r) => [r.id, r])));
  const vesselMap = $derived(new Map(vessels.map((v) => [v.id, v])));

  const editingTrip = $derived(trips.find((t) => t.id === editingId));

  const scheduledCount = $derived.by(() => {
    const now = Date.now();
    return trips.filter((t) => t.status === "scheduled" && Date.parse(t.departure_at) >= now).length;
  });

  const completedCount = $derived.by(() => {
    const now = Date.now();
    return trips.filter((t) => t.status === "scheduled" && Date.parse(t.departure_at) < now).length;
  });

  const postponedCount = $derived(trips.filter((t) => t.status === "postponed").length);
  const cancelledCount = $derived(trips.filter((t) => t.status === "cancelled").length);

  const inCaseCount = $derived(trips.filter((t) => activeCases[t.id]).length);

  const filteredTrips = $derived(
    sortTripsForSchedule(
      trips.filter(
        (trip) =>
          (statusFilter === "all" || trip.status === statusFilter) &&
          (!caseOnly || activeCases[trip.id]) &&
          matchesTripSearch(searchQuery, [routeName(trip), vesselName(trip)], trip.departure_at),
      ),
    ),
  );

  const filteredMobileTrips = $derived.by(() => {
    const now = Date.now();
    return sortTripsForSchedule(
      trips.filter((trip) => {
        if (!matchesTripSearch(searchQuery, [routeName(trip), vesselName(trip)], trip.departure_at)) {
          return false;
        }
        if (mobileTab === "scheduled") return trip.status === "scheduled" && Date.parse(trip.departure_at) >= now;
        if (mobileTab === "cases") return Boolean(activeCases[trip.id]);
        if (mobileTab === "completed") return trip.status === "scheduled" && Date.parse(trip.departure_at) < now;
        if (mobileTab === "postponed") return trip.status === "postponed";
        if (mobileTab === "cancelled") return trip.status === "cancelled";
        return true;
      }),
      now,
    );
  });

  const groupedMobileTrips = $derived.by(() => {
    const now = Date.now();
    const todayLabel = formatTripDate(new Date(now).toISOString());
    const groups: { key: string; dateLabel: string; completed: boolean; trips: Trip[] }[] = [];
    const byKey = new Map<string, { key: string; dateLabel: string; completed: boolean; trips: Trip[] }>();
    for (const trip of filteredMobileTrips) {
      const completed = isTripCompleted(trip.departure_at, now);
      const rawDate = formatTripDate(trip.departure_at);
      const key = `${completed ? "past" : "upcoming"}::${rawDate}`;
      let group = byKey.get(key);
      if (!group) {
        const isToday = rawDate === todayLabel;
        const dateLabel = isToday
          ? completed
            ? `Selesai · ${rawDate}`
            : `Hari ini · ${rawDate}`
          : rawDate;
        group = { key, dateLabel, completed, trips: [] };
        byKey.set(key, group);
        groups.push(group);
      }
      group.trips.push(trip);
    }
    return groups;
  });

  const mobileTabs = $derived.by(() => {
    const base: { id: typeof mobileTab; label: string; count: number }[] = [
      { id: "all", label: "Semua", count: trips.length },
      { id: "scheduled", label: "Terjadwal", count: scheduledCount },
      { id: "cases", label: "Kasus Aktif", count: inCaseCount },
      { id: "completed", label: "Selesai", count: completedCount },
    ];
    if (postponedCount > 0 || mobileTab === "postponed") {
      base.push({ id: "postponed", label: "Ditunda", count: postponedCount });
    }
    if (cancelledCount > 0 || mobileTab === "cancelled") {
      base.push({ id: "cancelled", label: "Dibatalkan", count: cancelledCount });
    }
    return base;
  });

  const emptyHint = $derived(
    (caseOnly || mobileTab === "cases") && !casesComplete
      ? "Status Kasus belum termuat lengkap. Coba muat ulang."
      : "Coba ubah kata kunci atau filternya.",
  );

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
    const capacity = vesselMap.get(trip.vessel_id)?.capacity;
    return `${participantCounts[trip.id] ?? "—"}${capacity === undefined ? "" : `/${capacity}`} Peserta`;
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

  function mobileStatusPillClass(status: TripStatus): string {
    if (status === "postponed") return "bg-[#fff4da] text-[#885311]";
    if (status === "cancelled") return "bg-[#ffeded] text-[#a63737]";
    return "bg-[#e5f4ef] text-[#176b73]";
  }

  function compactCaseBadgeClass(status: ActiveCase["status"]): string {
    if (status === "needs_manual_handling") return "bg-[#ffeded] text-[#a63737]";
    if (status === "approved" || status === "awaiting_responses") return "bg-[#e5f4ef] text-[#176b73]";
    if (status === "done") return "bg-[#e7f4ec] text-[#216843]";
    return "bg-[#fef3d6] text-[#9a6212]";
  }

  function tripClock(iso: string): string {
    const formatted = formatTripTime(iso);
    return formatted === "—" ? "—" : formatted.replace(" WIB", "").replace(".", ":");
  }

  function participantPercent(trip: Trip): number {
    const capacity = vesselMap.get(trip.vessel_id)?.capacity ?? 0;
    const count = participantCounts[trip.id] ?? 0;
    if (capacity <= 0 || count <= 0) return 0;
    return Math.min(100, Math.round((count / capacity) * 100));
  }

  function toggleExpandedTrip(id: string) {
    expandedTripId = expandedTripId === id ? null : id;
  }

  let casesRequestId = 0;

  function loadCaseStatuses(signal?: AbortSignal) {
    const requestId = ++casesRequestId;
    casesComplete = false;
    return loadActiveCases(signal).then(
      ({ byTrip, incomplete }) => {
        if (signal?.aborted || requestId !== casesRequestId) return;
        activeCases = byTrip;
        casesComplete = !incomplete;
        if (incomplete) listError = "Sebagian Kasus gagal dimuat, jadi badge Kasus mungkin belum lengkap. Coba muat ulang.";
      },
      () => {
        if (signal?.aborted || requestId !== casesRequestId) return;
        listError = "Status Kasus gagal dimuat. Coba muat ulang.";
      },
    );
  }

  // Data pelengkap: bila gagal, daftar Trip tetap tampil.
  function loadRelated(tripIds: string[], signal?: AbortSignal) {
    void loadParticipantCounts(tripIds, signal).then((counts) => {
      if (!signal?.aborted) participantCounts = { ...participantCounts, ...counts };
    });
    void loadCaseStatuses(signal);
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
    routeId = "";
    vesselId = "";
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
      if (err instanceof ApiError && err.status === 409 && err.code === "trip_in_case") {
        void loadCaseStatuses();
      }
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

{#snippet caseBadge(trip: Trip, activeCase: ActiveCase | undefined)}
  {#if activeCase}
    <a
      href={`${routes["pusat-ai"]}/${activeCase.id}`}
      onclick={(event) => follow(event, (path) => onNavigate?.(path))}
      aria-label={`Kasus: ${caseStatusLabel(activeCase.status)}. Buka Kasus untuk ${tripLabel(trip)}`}
      class="inline-flex min-h-[44px] items-center rounded-full md:min-h-0 md:py-1"
    >
      <Badge tone={caseStatusTone(activeCase.status)} glyph={caseStatusGlyph(activeCase.status)}>
        Kasus: {caseStatusLabel(activeCase.status)}
      </Badge>
    </a>
  {/if}
{/snippet}

{#snippet filters()}
  <div class="flex flex-wrap items-center gap-2.5 md:flex-nowrap">
    <div class="relative min-w-0 basis-full md:flex-1 md:basis-auto">
      <Icon
        name="search"
        size={17}
        class="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-[var(--ss-muted)]"
      />
      <input
        type="search"
        bind:value={searchQuery}
        placeholder="Cari rute, kapal, atau tanggal"
        aria-label="Cari rute, kapal, atau tanggal"
        class="min-h-[44px] w-full rounded-[13px] border border-[var(--ss-line)] bg-white pr-3 pl-10 text-[13.5px] text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
      />
    </div>

    <div class="relative flex-auto md:flex-none">
      <select
        bind:value={statusFilter}
        aria-label="Filter status trip"
        class="min-h-[44px] w-full appearance-none whitespace-nowrap rounded-[13px] border border-[var(--ss-line)] bg-white py-2 pr-8 pl-3.5 text-[13.5px] leading-[26px] font-bold text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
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

    <button
      type="button"
      aria-pressed={caseOnly}
      onclick={() => (caseOnly = !caseOnly)}
      class={[
        "inline-flex min-h-[44px] flex-auto cursor-pointer items-center justify-center gap-1.5 rounded-[13px] border px-3.5 text-[13.5px] font-bold whitespace-nowrap focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-[#48A9A6]/40 md:flex-none",
        caseOnly
          ? "border-[var(--ss-ocean)] bg-[var(--ss-ocean)] text-white"
          : "border-[var(--ss-line)] bg-white text-[var(--ss-coastal)]",
      ]}
    >
      {#if caseOnly}<Icon name="check" size={15} />{/if}
      Kasus aktif{inCaseCount > 0 ? ` (${inCaseCount})` : ""}
    </button>
  </div>
{/snippet}

<!-- ======================== TAMPILAN MOBILE (< 768px) ======================== -->
<div class="flex flex-col gap-4 md:hidden">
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
        <span>Jadwal Penyeberangan</span>
      </div>

      <h1 class="mt-2.5 text-[28px] leading-[1.15] font-extrabold tracking-[-0.025em] text-white">
        Daftar Trip
      </h1>
      <p class="mt-2 max-w-[255px] text-[13.5px] leading-relaxed text-white/85">
        Kelola jadwal keberangkatan, armada, dan biaya vendor operasional.
      </p>

      <div class="mt-5 flex flex-wrap gap-2.5">
        <button
          type="button"
          onclick={openCreateModal}
          disabled={loading}
          class="inline-flex min-h-[44px] flex-1 items-center justify-center gap-2 rounded-[13px] bg-[#f8bc5e] px-4 py-2.5 text-[13.5px] font-bold text-[#123b4a] shadow-[0_6px_16px_rgba(0,0,0,0.2)] transition active:scale-[0.98] disabled:opacity-60"
        >
          <Icon name="plus" size={16} />
          <span>Tambah Trip</span>
        </button>

        <button
          type="button"
          onclick={() => (csvModalOpen = true)}
          class="inline-flex min-h-[44px] items-center justify-center gap-1.5 rounded-[13px] border border-white/40 bg-[#123b4a]/65 px-4 py-2.5 text-[13.5px] font-semibold text-white backdrop-blur-[2px] transition active:scale-[0.98]"
        >
          <Icon name="upload" size={15} />
          <span>Impor CSV</span>
        </button>
      </div>
    </div>
  </section>

  <!-- Pencarian & Muat Ulang -->
  <div class="flex items-center gap-2">
    <div class="relative min-w-0 flex-1">
      <Icon
        name="search"
        size={17}
        class="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-[var(--ss-muted)]"
      />
      <input
        type="search"
        bind:value={searchQuery}
        placeholder="Cari rute, kapal, atau tanggal"
        aria-label="Cari rute, kapal, atau tanggal"
        class="min-h-[44px] w-full rounded-[14px] border border-[var(--ss-line)] bg-white pr-3 pl-10 text-[13.5px] text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/75 focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
      />
    </div>

    {#if live}
      <button
        type="button"
        onclick={reload}
        disabled={loading}
        aria-label="Muat ulang jadwal"
        title="Muat ulang"
        class="inline-flex h-[44px] w-[44px] shrink-0 items-center justify-center rounded-[14px] border border-[var(--ss-line)] bg-white text-[var(--ss-coastal)] transition active:scale-[0.96] disabled:opacity-50"
      >
        <svg
          xmlns="http://www.w3.org/2000/svg"
          width="17"
          height="17"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.7"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          class={loading ? "animate-spin" : ""}
        >
          <path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
          <path d="M3 3v5h5" />
          <path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
          <path d="M16 16h5v5" />
        </svg>
      </button>
    {/if}
  </div>

  <!-- Filter Pill Horizontal -->
  <div
    class="-mx-1 flex items-center gap-2 overflow-x-auto px-1 pb-0.5 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
    role="tablist"
    aria-label="Filter daftar Trip"
  >
    {#each mobileTabs as tab (tab.id)}
      <button
        type="button"
        role="tab"
        aria-selected={mobileTab === tab.id}
        onclick={() => (mobileTab = tab.id)}
        class={[
          "inline-flex min-h-[36px] shrink-0 items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-[13px] font-semibold whitespace-nowrap transition active:scale-[0.97]",
          mobileTab === tab.id
            ? "border-[#124e57] bg-[#124e57] text-white"
            : "border-[var(--ss-line)] bg-white text-[var(--ss-coastal)]",
        ]}
      >
        <span>{tab.label}</span>
        <span class={mobileTab === tab.id ? "text-white/75" : "text-[var(--ss-muted)]"}>{tab.count}</span>
      </button>
    {/each}
  </div>

  {@render messages()}

  <!-- Daftar Trip Dikelompokkan per Tanggal -->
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
  {:else if groupedMobileTrips.length === 0}
    <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center">
      <p class="text-sm font-semibold text-[var(--ss-coastal)]">Tidak ada Trip yang cocok</p>
      <p class="mt-1 text-xs text-[var(--ss-muted)]">{emptyHint}</p>
    </div>
  {:else}
    <div class="space-y-5">
      {#each groupedMobileTrips as group (group.key)}
        <section class="space-y-2.5">
          <div class="flex items-center justify-between px-0.5">
            <h2 class={["text-[14px] font-bold", group.completed ? "text-[var(--ss-muted)]" : "text-[var(--ss-coastal)]"]}>
              {group.dateLabel}
            </h2>
            <span class="text-[12.5px] font-medium text-[var(--ss-muted)]">
              {group.completed ? `${group.trips.length} Trip · Selesai` : `${group.trips.length} Trip`}
            </span>
          </div>

          <div class="space-y-2.5">
            {#each group.trips as trip (trip.id)}
              <article class="rounded-[18px] border border-[var(--ss-line)] bg-white px-4 py-3.5 shadow-[0_2px_10px_#123b4a08]">
                <div class="flex items-start gap-3.5">
                  <!-- Jam Keberangkatan -->
                  <div class="w-[46px] shrink-0 pt-0.5">
                    <p class="text-[15px] leading-tight font-bold text-[var(--ss-coastal)] tabular-nums">
                      {tripClock(trip.departure_at)}
                    </p>
                    <p class="mt-0.5 text-[11px] font-medium text-[var(--ss-muted)]">WIB</p>
                  </div>

                  <!-- Rute & Kapal -->
                  <div class="min-w-0 flex-1">
                    <a
                      href={`${routes["daftar-trip"]}/${trip.id}`}
                      onclick={(event) => follow(event, (path) => onNavigate?.(path))}
                      class="block truncate text-[15px] leading-snug font-bold text-[var(--ss-coastal)]"
                    >
                      {routeName(trip)}
                    </a>
                    <p class="mt-0.5 truncate text-[12.5px] text-[var(--ss-muted)]">
                      {vesselName(trip)}
                    </p>
                  </div>

                  <!-- Harga Vendor & Badge Kasus/Status -->
                  <div class="shrink-0 text-right">
                    <p class="text-[11px] leading-tight font-medium text-[var(--ss-muted)]">Harga vendor</p>
                    <p class="mt-0.5 text-[14px] leading-snug font-bold text-[var(--ss-coastal)] tabular-nums">
                      {#if trip.vendor_costs.length === 0}
                        —
                      {:else}
                        {formatRupiah(totalVendorCost(trip)).replace("Rp", "Rp ")}
                      {/if}
                    </p>
                    {#if activeCases[trip.id]}
                      <a
                        href={`${routes["pusat-ai"]}/${activeCases[trip.id].id}`}
                        onclick={(event) => follow(event, (path) => onNavigate?.(path))}
                        aria-label={`Kasus: ${caseStatusLabel(activeCases[trip.id].status)}. Buka Kasus untuk ${tripLabel(trip)}`}
                        class={["mt-1 inline-flex items-center rounded-md px-2 py-0.5 text-[11px] font-semibold", compactCaseBadgeClass(activeCases[trip.id].status)]}
                      >
                        Kasus: {caseStatusLabel(activeCases[trip.id].status)}
                      </a>
                    {:else if trip.status !== "scheduled"}
                      <span class={["mt-1 inline-flex items-center rounded-md px-2 py-0.5 text-[11px] font-semibold", mobileStatusPillClass(trip.status)]}>
                        {TRIP_STATUS_LABELS[trip.status] ?? trip.status}
                      </span>
                    {/if}
                  </div>
                </div>

                <!-- Baris Peserta & Progress Bar -->
                <div class="mt-3 flex items-center gap-3 pl-[59px]">
                  {#if onOpenParticipants}
                    <button
                      type="button"
                      onclick={() => onOpenParticipants(trip.id)}
                      aria-label={`${participantLabel(trip)}, buka daftar Peserta ${tripLabel(trip)}`}
                      class="shrink-0 text-[12.5px] font-semibold text-[var(--ss-ocean)]"
                    >
                      {participantLabel(trip)}
                    </button>
                  {:else}
                    <span class="shrink-0 text-[12.5px] font-semibold text-[var(--ss-ocean)]">
                      {participantLabel(trip)}
                    </span>
                  {/if}

                  <div class="h-1.5 flex-1 overflow-hidden rounded-full bg-[#e6eeef]" aria-hidden="true">
                    <div
                      class="h-full rounded-full bg-[#1f8a70] transition-[width] duration-300"
                      style={`width: ${participantPercent(trip)}%`}
                    ></div>
                  </div>

                  <button
                    type="button"
                    onclick={() => toggleExpandedTrip(trip.id)}
                    aria-expanded={expandedTripId === trip.id}
                    aria-label={expandedTripId === trip.id ? `Tutup aksi ${tripLabel(trip)}` : `Buka aksi ${tripLabel(trip)}`}
                    class="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-lg text-[var(--ss-muted)] transition hover:bg-[#eef3f5] active:scale-[0.95]"
                  >
                    <Icon name="chevron-right" size={16} class={expandedTripId === trip.id ? "rotate-90 transition-transform" : "transition-transform"} />
                  </button>
                </div>

                {#if expandedTripId === trip.id}
                  <div class="mt-3 flex items-center gap-2 border-t border-[#f0f4f5] pt-3">
                    <button
                      type="button"
                      onclick={() => (vendorDetailTrip = trip)}
                      aria-label={`Detail vendor ${tripLabel(trip)}`}
                      class="inline-flex min-h-[38px] flex-1 items-center justify-center rounded-[10px] bg-[#e9f5f2] px-3 py-1.5 text-xs font-semibold text-[var(--ss-ocean)] transition active:scale-[0.98]"
                    >
                      Detail Vendor
                    </button>
                    <button
                      type="button"
                      onclick={() => openEditModal(trip)}
                      aria-label={`Ubah ${tripLabel(trip)}`}
                      class="min-h-[38px] flex-1 rounded-[10px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
                    >
                      Ubah
                    </button>
                    <button
                      type="button"
                      disabled={deletingId !== null}
                      onclick={() => (pendingDelete = trip)}
                      aria-label={`Hapus ${tripLabel(trip)}`}
                      class="min-h-[38px] rounded-[10px] bg-[#ffeded] px-3 py-1.5 text-xs font-semibold text-[#a63737] transition active:scale-[0.98] disabled:opacity-60"
                    >
                      Hapus
                    </button>
                  </div>
                {/if}
              </article>
            {/each}
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>

<!-- Dialog untuk mobile dan desktop -->
<TripFormDialog
  open={tripModalOpen}
  editing={editingId !== null}
  subject={editingTrip
    ? `${routeName(editingTrip)} · ${formatTripDate(editingTrip.departure_at)}, ${formatTripTime(editingTrip.departure_at)}`
    : ""}
  activeCase={editingTrip && activeCases[editingTrip.id]}
  caseUnknown={editingTrip !== undefined && !casesComplete}
  participantCount={editingTrip && participantCounts[editingTrip.id]}
  {live}
  {saving}
  {formError}
  {routesList}
  {vessels}
  bind:routeId
  bind:vesselId
  bind:departureLocal
  bind:vendorCosts
  {onNavigate}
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

<!-- Dialog Detail Vendor Trip -->
{#if vendorDetailTrip}
  <div
    class="fixed inset-0 z-50 flex items-end justify-center bg-[#0f2b36]/45 p-3 backdrop-blur-[1px] sm:items-center"
    role="dialog"
    aria-modal="true"
    aria-labelledby="vendor-detail-title"
  >
    <button
      type="button"
      aria-label="Tutup detail vendor"
      class="fixed inset-0 cursor-default"
      onclick={() => (vendorDetailTrip = null)}
    ></button>

    <div class="relative z-10 w-full max-w-md rounded-[22px] border border-[var(--ss-line)] bg-white p-5 shadow-[0_20px_50px_-15px_rgba(15,43,54,0.4)]">
      <div class="flex items-start justify-between gap-3">
        <div class="min-w-0">
          <h2 id="vendor-detail-title" class="text-[17px] font-bold text-[var(--ss-coastal)]">
            Detail Vendor
          </h2>
          <p class="mt-0.5 truncate text-xs text-[var(--ss-muted)]">
            {routeName(vendorDetailTrip)} · {formatTripDate(vendorDetailTrip.departure_at)}, {formatTripTime(vendorDetailTrip.departure_at)}
          </p>
        </div>
        <button
          type="button"
          onclick={() => (vendorDetailTrip = null)}
          aria-label="Tutup"
          class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--ss-muted)] hover:bg-[#eef3f5]"
        >
          <Icon name="close" size={16} />
        </button>
      </div>

      {#if vendorDetailTrip.vendor_costs.length === 0}
        <div class="mt-4 rounded-2xl border border-dashed border-[var(--ss-line)] bg-[#f8fbfb] p-5 text-center">
          <p class="text-sm font-semibold text-[var(--ss-coastal)]">Belum ada biaya vendor</p>
          <p class="mt-1 text-xs text-[var(--ss-muted)]">
            Tambahkan rincian vendor lewat tombol Ubah Trip agar simulasi finansial lebih akurat.
          </p>
        </div>
      {:else}
        <ul class="mt-4 divide-y divide-[#eef3f5] rounded-2xl border border-[var(--ss-line)] bg-[#fbfdfd] px-3.5">
          {#each vendorDetailTrip.vendor_costs as item, index (`${item.name}-${index}`)}
            <li class="flex items-center justify-between gap-3 py-3">
              <div class="min-w-0">
                <p class="truncate text-[13.5px] font-semibold text-[var(--ss-coastal)]">
                  {item.name || "Biaya vendor"}
                </p>
                <span
                  class={[
                    "mt-1 inline-flex items-center rounded-md px-2 py-0.5 text-[11px] font-semibold",
                    item.refundable
                      ? "bg-[#e7f4ec] text-[#216843]"
                      : "bg-[#eef3f5] text-[var(--ss-muted)]",
                  ]}
                >
                  {item.refundable ? "Bisa refund" : "Non-refund"}
                </span>
              </div>
              <p class="shrink-0 text-[14px] font-bold text-[var(--ss-coastal)] tabular-nums">
                {formatRupiah(item.amount).replace("Rp", "Rp ")}
              </p>
            </li>
          {/each}
        </ul>

        <div class="mt-3 flex items-center justify-between rounded-xl bg-[#eef6f5] px-3.5 py-2.5">
          <span class="text-xs font-semibold text-[var(--ss-muted)]">
            Total ({vendorDetailTrip.vendor_costs.length} item)
          </span>
          <span class="text-[15px] font-extrabold text-[var(--ss-coastal)] tabular-nums">
            {formatRupiah(totalVendorCost(vendorDetailTrip)).replace("Rp", "Rp ")}
          </span>
        </div>
      {/if}

      <div class="mt-4 flex items-center gap-2">
        <button
          type="button"
          onclick={() => {
            const target = vendorDetailTrip;
            vendorDetailTrip = null;
            if (target) openEditModal(target);
          }}
          class="min-h-[42px] flex-1 rounded-[12px] border border-[var(--ss-line)] bg-white px-4 py-2 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
        >
          Ubah Trip
        </button>
        <button
          type="button"
          onclick={() => (vendorDetailTrip = null)}
          class="min-h-[42px] flex-1 rounded-[12px] bg-[#124e57] px-4 py-2 text-xs font-semibold text-white transition active:scale-[0.98]"
        >
          Tutup
        </button>
      </div>
    </div>
  </div>
{/if}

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

    <div class="mt-4 max-w-2xl">{@render filters()}</div>

    {#if !live}
      <p class="mt-4 text-sm text-[var(--ss-muted)]">Daftar Trip dari server akan tampil setelah Anda masuk.</p>
    {:else if loading}
      <p role="status" class="mt-4 text-sm text-[var(--ss-muted)]">Memuat daftar Trip...</p>
    {:else if trips.length === 0}
      <p class="mt-4 text-sm text-[var(--ss-muted)]">Belum ada Trip. Pakai Tambah Trip atau Impor CSV untuk mulai.</p>
    {:else if filteredTrips.length === 0}
      <p class="mt-4 text-sm text-[var(--ss-muted)]">Tidak ada Trip yang cocok. {emptyHint}</p>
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
                  <a
                    href={`${routes["daftar-trip"]}/${trip.id}`}
                    onclick={(event) => follow(event, (path) => onNavigate?.(path))}
                    class="font-semibold text-[var(--ss-coastal)] underline-offset-4 hover:text-[var(--ss-ocean)] hover:underline"
                  >
                    {routeName(trip)}
                  </a>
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
