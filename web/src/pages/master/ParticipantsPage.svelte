<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import ConfirmDeleteDialog from "../../components/ui/ConfirmDeleteDialog.svelte";
  import CsvImportCard from "../../components/master/CsvImportCard.svelte";
  import { ApiError } from "../../lib/api/client";
  import { formatRupiah, formatWib } from "../../lib/format";
  import {
    createParticipant,
    deleteParticipant,
    listParticipants,
    listRoutes,
    listTrips,
    listVessels,
    updateParticipant,
    type Participant,
    type Route,
    type Trip,
    type Vessel,
  } from "../../lib/api/master";

  let {
    live = false,
    initialTripId = null,
    onNavigate,
  }: {
    live?: boolean;
    initialTripId?: string | null;
    onNavigate?: (path: string) => void;
  } = $props();

  let trips = $state<Trip[]>([]);
  let routesList = $state<Route[]>([]);
  let vessels = $state<Vessel[]>([]);
  let participants = $state<Participant[]>([]);

  let selectedTripId = $state("");
  let loadingTrips = $state(false);
  let loadingParticipants = $state(false);
  let saving = $state(false);
  let deletingId = $state<string | null>(null);
  let pendingDelete = $state<Participant | null>(null);
  let editingId = $state<string | null>(null);

  let name = $state("");
  let whatsapp = $state("62");
  let amountPaid = $state(0);
  let returnDate = $state("");

  let listError = $state("");
  let formError = $state("");
  let feedback = $state("");

  const routeMap = $derived(new Map(routesList.map((r) => [r.id, r])));
  const vesselMap = $derived(new Map(vessels.map((v) => [v.id, v])));

  function tripLabel(trip: Trip): string {
    const routeName = routeMap.get(trip.route_id)?.name ?? trip.route_id.slice(0, 8);
    const vesselName = vesselMap.get(trip.vessel_id)?.name ?? trip.vessel_id.slice(0, 8);
    return `${routeName} · ${vesselName} · ${formatWib(trip.departure_at)}`;
  }

  async function loadTripsAndRefs(signal?: AbortSignal) {
    loadingTrips = true;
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
      if (initialTripId && t.some((item) => item.id === initialTripId)) {
        selectedTripId = initialTripId;
      } else if (!selectedTripId && t.length > 0) {
        selectedTripId = t[0].id;
      }
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      listError = err instanceof ApiError ? err.message : "Gagal memuat daftar Trip.";
    } finally {
      loadingTrips = false;
    }
  }

  async function loadTripParticipants(tripId: string, signal?: AbortSignal) {
    if (!tripId) {
      participants = [];
      return;
    }
    loadingParticipants = true;
    listError = "";
    try {
      participants = await listParticipants(tripId, signal);
    } catch (err) {
      if (err instanceof ApiError && err.code === "aborted") return;
      listError = err instanceof ApiError ? err.message : "Gagal memuat daftar Peserta.";
    } finally {
      loadingParticipants = false;
    }
  }

  $effect(() => {
    if (!live) return;
    const controller = new AbortController();
    void loadTripsAndRefs(controller.signal);
    return () => controller.abort();
  });

  $effect(() => {
    if (!live || !selectedTripId) return;
    const controller = new AbortController();
    void loadTripParticipants(selectedTripId, controller.signal);
    return () => controller.abort();
  });

  function resetForm() {
    editingId = null;
    name = "";
    whatsapp = "62";
    amountPaid = 0;
    returnDate = "";
    formError = "";
  }

  function startEdit(participant: Participant) {
    editingId = participant.id;
    name = participant.name;
    whatsapp = participant.whatsapp;
    amountPaid = participant.amount_paid;
    returnDate = participant.return_date ?? "";
    formError = "";
    feedback = "";
  }

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    if (!live || saving || !selectedTripId) return;

    saving = true;
    formError = "";
    feedback = "";
    const payload = {
      name: name.trim(),
      whatsapp: whatsapp.trim(),
      amount_paid: Number(amountPaid),
      return_date: returnDate.trim() ? returnDate.trim() : null,
    };

    try {
      if (editingId) {
        const updated = await updateParticipant(editingId, payload);
        participants = participants.map((p) => (p.id === updated.id ? updated : p));
        feedback = `Data Peserta "${updated.name}" berhasil diperbarui.`;
      } else {
        const created = await createParticipant(selectedTripId, payload);
        participants = [...participants, created].sort((a, b) => a.name.localeCompare(b.name, "id"));
        feedback = `Peserta "${created.name}" berhasil ditambahkan.`;
      }
      resetForm();
    } catch (err) {
      formError = err instanceof ApiError ? err.message : "Gagal menyimpan data Peserta.";
    } finally {
      saving = false;
    }
  }

  async function handleDelete(participant: Participant) {
    if (!live || deletingId) return;
    deletingId = participant.id;
    listError = "";
    feedback = "";
    try {
      await deleteParticipant(participant.id);
      participants = participants.filter((p) => p.id !== participant.id);
      if (editingId === participant.id) resetForm();
      feedback = `Peserta "${participant.name}" telah dihapus.`;
    } catch (err) {
      listError = err instanceof ApiError ? err.message : "Gagal menghapus Peserta.";
    } finally {
      deletingId = null;
      pendingDelete = null;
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
            Masuk ke akun Operator untuk mengelola Peserta dan mengimpor CSV langsung ke server.
          </p>
        </div>
        {#if onNavigate}
          <Button onclick={() => onNavigate("/masuk")}>Masuk sekarang</Button>
        {/if}
      </div>
    </Card>
  {/if}

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="min-w-0 flex-1">
        <label for="participant-trip-select" class="block text-xs font-semibold text-[var(--ss-coastal)]">
          Pilih Trip
        </label>
        <select
          id="participant-trip-select"
          bind:value={selectedTripId}
          disabled={!live || loadingTrips || trips.length === 0}
          onchange={() => resetForm()}
          class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
        >
          {#if trips.length === 0}
            <option value="">Belum ada Trip</option>
          {:else}
            {#each trips as trip (trip.id)}
              <option value={trip.id}>{tripLabel(trip)}</option>
            {/each}
          {/if}
        </select>
      </div>
      {#if live && trips.length === 0 && onNavigate}
        <Button variant="secondary" onclick={() => onNavigate("/dashboard/trip")}>
          Buat Trip dulu
        </Button>
      {/if}
    </div>
  </Card>

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div>
        <h2 class="text-base font-bold text-[var(--ss-coastal)]">
          {editingId ? "Ubah Data Peserta" : "Tambah Peserta Baru"}
        </h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">
          Nomor WhatsApp diawali 62 tanpa tanda tambah atau spasi (contoh: 6281234567890).
        </p>
      </div>
      {#if editingId}
        <Button size="sm" variant="ghost" onclick={resetForm}>Batal ubah</Button>
      {/if}
    </div>

    <form onsubmit={handleSubmit} class="mt-4 space-y-4" novalidate>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div>
          <label for="participant-name" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Nama Peserta
          </label>
          <input
            id="participant-name"
            type="text"
            bind:value={name}
            placeholder="Contoh: Rina Putri"
            disabled={!live || !selectedTripId || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>

        <div>
          <label for="participant-wa" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Nomor WhatsApp
          </label>
          <input
            id="participant-wa"
            type="text"
            inputmode="numeric"
            bind:value={whatsapp}
            placeholder="6281234567890"
            disabled={!live || !selectedTripId || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>

        <div>
          <label for="participant-paid" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Nominal Dibayar (Rp)
          </label>
          <input
            id="participant-paid"
            type="number"
            min="0"
            step="1000"
            bind:value={amountPaid}
            disabled={!live || !selectedTripId || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
        </div>

        <div>
          <label for="participant-return" class="block text-xs font-semibold text-[var(--ss-coastal)]">
            Tanggal Pulang Peserta (opsional)
          </label>
          <input
            id="participant-return"
            type="date"
            bind:value={returnDate}
            disabled={!live || !selectedTripId || saving}
            class="mt-1 w-full rounded-[var(--ss-radius-control)] border border-[var(--ss-line)] bg-white px-3 py-2 text-sm text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
          />
          <p class="mt-1 text-[11px] text-[var(--ss-muted)]">
            Membantu agen mengetahui apakah Peserta masih bisa ikut jadwal pengganti.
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
        <Button type="submit" loading={saving} disabled={!live || !selectedTripId}>
          {editingId ? "Simpan Perubahan" : "Tambah Peserta"}
        </Button>
        {#if editingId}
          <Button variant="secondary" onclick={resetForm} disabled={saving}>Batal</Button>
        {/if}
      </div>
    </form>
  </Card>

  <CsvImportCard
    kind="participants"
    {live}
    onImported={() => {
      if (selectedTripId) void loadTripParticipants(selectedTripId);
    }}
  />

  <Card>
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-base font-bold text-[var(--ss-coastal)]">Daftar Peserta</h2>
      {#if live && selectedTripId}
        <Button
          size="sm"
          variant="secondary"
          onclick={() => loadTripParticipants(selectedTripId)}
          disabled={loadingParticipants}
        >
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
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Daftar Peserta akan tampil setelah Anda masuk.</p>
    {:else if !selectedTripId}
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Pilih Trip terlebih dahulu untuk melihat Pesertanya.</p>
    {:else if loadingParticipants}
      <p role="status" class="mt-3 text-sm text-[var(--ss-muted)]">Memuat daftar Peserta...</p>
    {:else if participants.length === 0}
      <p class="mt-3 text-sm text-[var(--ss-muted)]">Belum ada Peserta di Trip ini.</p>
    {:else}
      <div class="mt-4 overflow-x-auto">
        <table class="w-full text-left text-sm">
          <thead class="border-b border-[var(--ss-line)] text-xs text-[var(--ss-muted)]">
            <tr>
              <th class="pb-2.5 pr-4 font-semibold">Nama</th>
              <th class="pb-2.5 pr-4 font-semibold">WhatsApp</th>
              <th class="pb-2.5 pr-4 font-semibold">Dibayar</th>
              <th class="pb-2.5 pr-4 font-semibold">Tanggal Pulang</th>
              <th class="pb-2.5 text-right font-semibold">Aksi</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-[var(--ss-line)]">
            {#each participants as participant (participant.id)}
              <tr>
                <td class="py-3 pr-4 font-semibold text-[var(--ss-coastal)]">{participant.name}</td>
                <td class="py-3 pr-4 font-mono text-xs text-[var(--ss-muted)]">{participant.whatsapp}</td>
                <td class="py-3 pr-4 text-[var(--ss-coastal)]">{formatRupiah(participant.amount_paid)}</td>
                <td class="py-3 pr-4 text-[var(--ss-muted)]">{participant.return_date ?? "—"}</td>
                <td class="py-3 text-right">
                  <div class="inline-flex gap-2">
                    <Button size="sm" variant="secondary" onclick={() => startEdit(participant)}>
                      Ubah
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      loading={deletingId === participant.id}
                      disabled={deletingId !== null}
                      onclick={() => (pendingDelete = participant)}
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

<ConfirmDeleteDialog
  open={pendingDelete !== null}
  title="Hapus Peserta?"
  itemLabel="Peserta"
  itemName={pendingDelete?.name ?? ""}
  itemDetail={pendingDelete
    ? `${pendingDelete.whatsapp} · ${formatRupiah(pendingDelete.amount_paid)}`
    : ""}
  description="Data peserta ini akan dihapus dari daftar Trip. Tindakan ini tidak dapat dibatalkan."
  loading={deletingId !== null}
  onClose={() => (pendingDelete = null)}
  onConfirm={() => {
    if (pendingDelete) void handleDelete(pendingDelete);
  }}
/>
