<script lang="ts">
  import Card from "../../components/ui/Card.svelte";
  import Button from "../../components/ui/Button.svelte";
  import Badge from "../../components/ui/Badge.svelte";
  import Icon from "../../components/icons/DashboardIcon.svelte";
  import ConfirmDeleteDialog from "../../components/ui/ConfirmDeleteDialog.svelte";
  import CsvImportCard from "../../components/master/CsvImportCard.svelte";
  import CsvImportDialog from "../../components/master/CsvImportDialog.svelte";
  import ParticipantFormDialog from "../../components/master/ParticipantFormDialog.svelte";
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

  // State khusus tampilan mobile (pencarian dan pop-up modal).
  let searchQuery = $state("");
  let participantModalOpen = $state(false);
  let csvModalOpen = $state(false);

  const routeMap = $derived(new Map(routesList.map((r) => [r.id, r])));
  const vesselMap = $derived(new Map(vessels.map((v) => [v.id, v])));
  const selectedTrip = $derived(trips.find((t) => t.id === selectedTripId) ?? null);

  const filteredMobileParticipants = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return participants;
    return participants.filter(
      (p) =>
        p.name.toLowerCase().includes(q) ||
        p.whatsapp.toLowerCase().includes(q) ||
        (p.return_date ?? "").toLowerCase().includes(q),
    );
  });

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

  function openCreateModal() {
    resetForm();
    feedback = "";
    participantModalOpen = true;
  }

  function openEditModal(participant: Participant) {
    startEdit(participant);
    participantModalOpen = true;
  }

  function closeParticipantModal() {
    participantModalOpen = false;
    if (editingId) resetForm();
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
      participantModalOpen = false;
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

<!-- ======================== TAMPILAN MOBILE (< 768px) ======================== -->
<div class="flex flex-col gap-5 md:hidden">
  {#if !live}
    <div class="flex items-center justify-between gap-3 rounded-2xl border border-[var(--ss-line)] bg-white p-3.5 shadow-[var(--ss-shadow-control)]">
      <div class="min-w-0">
        <Badge tone="info">Mode simulasi</Badge>
        <p class="mt-1.5 text-xs leading-relaxed text-[var(--ss-muted)]">
          Masuk ke akun Operator untuk mengelola Peserta dan mengimpor CSV dari server.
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
    aria-label="Ringkasan Daftar Peserta"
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
        <Icon name="users" size={14} class="text-[#f4c27a]" />
        <span>Manifes Penumpang</span>
      </div>

      <h1 class="mt-2.5 text-[28px] leading-[1.15] font-extrabold tracking-[-0.025em] text-white">
        Daftar Peserta
      </h1>
      <p class="mt-2 max-w-[255px] text-[13.5px] leading-relaxed text-white/85">
        Kelola peserta, kontak WhatsApp, dan nominal pembayaran per Trip.
      </p>

      <div class="mt-5 flex flex-wrap gap-2.5">
        <button
          type="button"
          onclick={openCreateModal}
          class="inline-flex min-h-[44px] flex-1 items-center justify-center gap-2 rounded-[13px] bg-[#f8bc5e] px-4 py-2.5 text-[13.5px] font-bold text-[#123b4a] shadow-[0_6px_16px_rgba(0,0,0,0.2)] transition active:scale-[0.98]"
        >
          <Icon name="plus" size={16} />
          <span>Tambah Peserta</span>
        </button>

        {#if live && selectedTripId}
          <button
            type="button"
            onclick={() => loadTripParticipants(selectedTripId)}
            disabled={loadingParticipants}
            class="inline-flex min-h-[44px] items-center justify-center rounded-[13px] border border-white/40 bg-[#123b4a]/65 px-4 py-2.5 text-[13.5px] font-semibold text-white backdrop-blur-[2px] transition active:scale-[0.98] disabled:opacity-60"
          >
            {loadingParticipants ? "Memuat..." : "Muat ulang"}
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

  <!-- Peserta Terdaftar -->
  <section class="space-y-3.5" aria-labelledby="mobile-participants-heading">
    <div class="flex items-start justify-between gap-2.5">
      <div class="min-w-0">
        <h2
          id="mobile-participants-heading"
          class="text-[22px] leading-tight font-extrabold tracking-[-0.02em] text-[var(--ss-coastal)]"
        >
          Peserta Terdaftar
        </h2>
        <p class="mt-1 text-[13px] text-[var(--ss-muted)]">
          Data WhatsApp dan tanggal pulang dipakai agen AI saat menyusun jadwal pengganti.
        </p>
      </div>

      <button
        type="button"
        onclick={() => (csvModalOpen = true)}
        class="inline-flex min-h-[38px] shrink-0 items-center gap-1.5 rounded-[11px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-bold text-[var(--ss-coastal)] shadow-[0_2px_6px_#123b4a08] transition active:scale-[0.98]"
      >
        <Icon name="upload" size={14} />
        <span>Impor CSV</span>
      </button>
    </div>

    <!-- Pilih Trip & Pencarian -->
    <div class="space-y-2.5">
      <div class="relative">
        <select
          id="mobile-participant-trip-select"
          bind:value={selectedTripId}
          aria-label="Pilih Trip"
          disabled={!live || loadingTrips || trips.length === 0}
          onchange={() => resetForm()}
          class="min-h-[44px] w-full appearance-none rounded-[13px] border border-[var(--ss-line)] bg-white py-2.5 pr-9 pl-3.5 text-[13.5px] font-bold text-[var(--ss-coastal)] focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20 disabled:bg-[var(--ss-warm)]"
        >
          {#if trips.length === 0}
            <option value="">Belum ada Trip</option>
          {:else}
            {#each trips as trip (trip.id)}
              <option value={trip.id}>{tripLabel(trip)}</option>
            {/each}
          {/if}
        </select>
        <Icon
          name="chevron-down"
          size={15}
          class="pointer-events-none absolute top-1/2 right-3 -translate-y-1/2 text-[var(--ss-coastal)]"
        />
      </div>

      {#if live && trips.length === 0 && onNavigate}
        <Button variant="secondary" onclick={() => onNavigate("/dashboard/trip")} class="w-full">
          Buat Trip dulu
        </Button>
      {/if}

      <div class="relative">
        <Icon
          name="search"
          size={17}
          class="pointer-events-none absolute top-1/2 left-3.5 -translate-y-1/2 text-[var(--ss-muted)]"
        />
        <input
          type="search"
          bind:value={searchQuery}
          placeholder="Cari nama atau nomor WhatsApp"
          aria-label="Cari nama atau nomor WhatsApp"
          class="min-h-[44px] w-full rounded-[13px] border border-[var(--ss-line)] bg-white pr-3 pl-10 text-[13.5px] text-[var(--ss-coastal)] placeholder:text-[var(--ss-muted)]/75 focus:border-[var(--ss-ocean)] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
        />
      </div>
    </div>

    <!-- Daftar Kartu Peserta -->
    {#if !live}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Daftar Peserta akan tampil setelah Anda masuk.
      </div>
    {:else if !selectedTripId}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Pilih Trip terlebih dahulu untuk melihat Pesertanya.
      </div>
    {:else if loadingParticipants}
      <div role="status" class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center text-sm text-[var(--ss-muted)]">
        Memuat daftar Peserta...
      </div>
    {:else if participants.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-6 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Belum ada Peserta di Trip ini</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">
          Ketuk tombol Tambah Peserta di atas atau impor dari file CSV.
        </p>
      </div>
    {:else if filteredMobileParticipants.length === 0}
      <div class="rounded-[18px] border border-[var(--ss-line)] bg-white p-5 text-center">
        <p class="text-sm font-semibold text-[var(--ss-coastal)]">Tidak ada Peserta yang cocok</p>
        <p class="mt-1 text-xs text-[var(--ss-muted)]">Coba ubah kata kunci pencarian Anda.</p>
      </div>
    {:else}
      <div class="space-y-3">
        {#each filteredMobileParticipants as participant (participant.id)}
          <article class="rounded-[18px] border border-[var(--ss-line)] bg-white p-4 shadow-[0_2px_10px_#123b4a0a]">
            <div class="flex items-start justify-between gap-2.5">
              <div class="flex min-w-0 items-center gap-3">
                <span class="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl bg-[#eef3f5] text-[var(--ss-coastal)]">
                  <Icon name="users" size={20} />
                </span>
                <div class="min-w-0">
                  <h3 class="truncate text-[15px] leading-snug font-bold text-[var(--ss-coastal)]">
                    {participant.name}
                  </h3>
                  <p class="mt-0.5 truncate font-mono text-[12.5px] text-[var(--ss-muted)]">
                    {participant.whatsapp}
                  </p>
                </div>
              </div>

              <span
                class={[
                  "inline-flex shrink-0 items-center rounded-full px-2.5 py-1 text-[11.5px] font-semibold",
                  participant.return_date
                    ? "bg-[#fff4da] text-[#885311]"
                    : "bg-[#e5f4ef] text-[#176b73]",
                ]}
              >
                {participant.return_date ? "Ada tgl pulang" : "Fleksibel"}
              </span>
            </div>

            <div class="my-3.5 border-t border-[#edf2f4]"></div>

            <div class="flex items-start justify-between gap-3">
              <div class="flex items-start gap-2.5">
                <Icon name="finance" size={16} class="mt-0.5 text-[var(--ss-muted)]" />
                <div>
                  <p class="text-[12px] text-[var(--ss-muted)]">Nominal dibayar</p>
                  <p class="mt-0.5 text-[14px] font-bold text-[var(--ss-coastal)]">
                    {formatRupiah(participant.amount_paid)}
                  </p>
                </div>
              </div>

              <div class="shrink-0 text-right">
                <p class="text-[12px] text-[var(--ss-muted)]">Tanggal pulang</p>
                <p class="mt-0.5 text-[14px] font-extrabold text-[var(--ss-coastal)]">
                  {participant.return_date ?? "—"}
                </p>
              </div>
            </div>

            <div class="mt-3.5 flex items-center gap-2 border-t border-[#f0f4f5] pt-3">
              <button
                type="button"
                onclick={() => openEditModal(participant)}
                class="min-h-[36px] flex-1 rounded-[10px] border border-[var(--ss-line)] bg-white px-3 py-1.5 text-xs font-semibold text-[var(--ss-coastal)] transition active:scale-[0.98]"
              >
                Ubah
              </button>
              <button
                type="button"
                disabled={deletingId !== null}
                onclick={() => (pendingDelete = participant)}
                class="min-h-[36px] rounded-[10px] bg-[#ffeded] px-3 py-1.5 text-xs font-semibold text-[#a63737] transition active:scale-[0.98] disabled:opacity-60"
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

<!-- Pop-up Modal Tambah / Ubah Peserta untuk Mobile -->
<ParticipantFormDialog
  open={participantModalOpen}
  editing={editingId !== null}
  {live}
  {saving}
  disabled={!selectedTripId}
  tripSummary={selectedTrip ? tripLabel(selectedTrip) : ""}
  {formError}
  bind:name
  bind:whatsapp
  bind:amountPaid
  bind:returnDate
  onClose={closeParticipantModal}
  onSubmit={handleSubmit}
/>

<!-- Pop-up Modal Impor CSV Peserta untuk Mobile -->
<CsvImportDialog
  open={csvModalOpen}
  kind="participants"
  {live}
  onClose={() => (csvModalOpen = false)}
  onImported={() => {
    if (selectedTripId) void loadTripParticipants(selectedTripId);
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
