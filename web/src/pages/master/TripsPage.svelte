<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import CsvImportCard from "../../components/master/CsvImportCard.svelte";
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
  let editingId = $state<string | null>(null);

  let routeId = $state("");
  let vesselId = $state("");
  let departureLocal = $state("");
  let vendorCosts = $state<VendorCost[]>([]);

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  const routeMap = $derived(new Map(routesList.map((r) => [r.id, r])));
  const vesselMap = $derived(new Map(vessels.map((v) => [v.id, v])));

  function statusTone(status: TripStatus): "info" | "warning" | "danger" {
    if (status === "postponed") return "warning";
    if (status === "cancelled") return "danger";
    return "info";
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
      if (editingId === trip.id) resetForm();
      feedback = "Trip telah dihapus.";
    } catch (err) {
      listError = err instanceof ApiError ? err.message : "Gagal menghapus Trip.";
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
