<script lang="ts">
  import { tick } from "svelte";
  import type { AuthSession, UserRole } from "../../lib/api/auth";
  import { routes } from "../../lib/config/navigation";
  import { dashboardTrips } from "../../lib/mocks/dashboardTrips";
  import { RECENT_CASES } from "../dashboard/dashboardData";
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import Badge from "../ui/Badge.svelte";

  let { title, session, role, onRole, onToggle, onNavigate, onLogout }: {
    title: string;
    session: AuthSession | null;
    role: UserRole;
    onRole: (role: UserRole) => void;
    onToggle: () => void;
    onNavigate: (path: string) => void;
    onLogout?: () => void;
  } = $props();

  const name = $derived(session?.user.email ?? "Mirza Khairi");
  const initials = $derived(session ? name.slice(0, 2).toUpperCase() : "MK");
  const roleLabel = $derived(role === "owner" ? "Owner" : "Admin Ops");
  const entries = [
    ...RECENT_CASES.map(item => ({
      label: item.title, detail: item.id + " · " + item.statusLabel,
      path: routes["pusat-ai"] + "/" + item.id,
    })),
    ...dashboardTrips.map(item => ({
      label: item.name, detail: item.id + " · " + item.vessel,
      path: routes["daftar-trip"] + "/" + item.id,
    })),
  ];

  let panel = $state<"search" | "profile" | "alerts" | null>(null);
  let unread = $state(true);
  let query = $state("");
  let header: HTMLElement;
  let input = $state<HTMLInputElement>();
  let trigger: HTMLButtonElement;
  let results = $derived(entries.filter(item =>
    (item.label + " " + item.detail).toLowerCase().includes(query.toLowerCase().trim())
  ));

  async function toggle(next: NonNullable<typeof panel>, button: HTMLButtonElement) {
    trigger = button;
    panel = panel === next ? null : next;
    if (panel === "alerts") unread = false;
    if (panel === "search") {
      query = "";
      await tick();
      input?.focus();
    }
  }

  function visit(path: string) {
    panel = null;
    onNavigate(path);
  }

  function keyboard(event: KeyboardEvent) {
    if (document.querySelector("dialog[open]")) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      if (panel === "search") input?.focus();
      else header.querySelector<HTMLButtonElement>(".search")?.click();
    } else if (panel && event.key === "Escape") {
      panel = null;
      trigger.focus();
    } else if (panel === "search" && event.target === input && event.key === "Enter" && results[0]) {
      visit(results[0].path);
    }
  }

  function closeOutside(event: Event) {
    if (panel && !header.contains(event.target as Node)) panel = null;
  }
</script>

<svelte:window onkeydown={keyboard} onpointerdown={closeOutside} onfocusin={closeOutside} />

<header bind:this={header}>
  <div class="title">
    <button class="icon" aria-label="Buka atau ringkas menu" onclick={() => { panel = null; onToggle(); }}>
      <DashboardIcon name="sidebar" size={19} />
    </button>
    <strong>{title}</strong>
  </div>

  <button class="search" aria-label="Cari Trip atau Kasus" aria-expanded={panel === "search"}
    aria-keyshortcuts="Control+k Meta+k" onclick={(e) => toggle("search", e.currentTarget)}>
    <DashboardIcon name="search" />
    <span>Cari Trip, Kasus…</span><kbd>Ctrl K</kbd>
  </button>
  {#if panel === "search"}
    <div class="popover results">
      <input type="search" bind:this={input} bind:value={query} aria-label="Kata pencarian"
        placeholder="Nama Trip, Kapal, atau ID Kasus" />
      {#each results as item (item.path)}
        <button onclick={() => visit(item.path)}>{item.label}<small>{item.detail}</small></button>
      {:else}
        <p class="p-3">Tidak ada Trip atau Kasus yang cocok.</p>
      {/each}
    </div>
  {/if}

  <div class="actions">
    <Badge tone="info" class="whitespace-nowrap max-sm:px-2 max-sm:text-[10px]">Simulasi</Badge>
    <button class={["icon", { unread }]} aria-label="Notifikasi" aria-expanded={panel === "alerts"}
      onclick={(e) => toggle("alerts", e.currentTarget)}>
      <DashboardIcon name="bell" size={20} />
    </button>
    {#if panel === "alerts"}
      <div class="popover">
        <strong>Notifikasi simulasi</strong>
        <button onclick={() => visit(routes["cuaca-maklumat"])}>Gelombang sedang di Sabang</button>
        <button onclick={() => visit(entries[0].path)}>{entries[0].detail}</button>
        <button onclick={() => visit(routes.outbox)}>Pengingat Peserta di Outbox</button>
      </div>
    {/if}
    <button class="profile" aria-label="Profil dan peran" aria-expanded={panel === "profile"}
      onclick={(e) => toggle("profile", e.currentTarget)}>
      <span class="avatar">{initials}</span>
      <span class="hidden sm:block"><strong>{name}</strong><small>{roleLabel}</small></span>
      <DashboardIcon name="chevron-down" size={15} class="hidden sm:block" />
    </button>
    {#if panel === "profile"}
      <div class="popover">
        <strong>{name}<small>{session?.operator.name ?? "Sabang Explorer"} · {roleLabel}</small></strong>
        {#if !session}
          <small class="px-3">Pilih peran simulasi</small>
          {#each (["owner", "admin_ops"] as const) as value}
            <button aria-pressed={role === value} onclick={() => { onRole(value); panel = null; trigger.focus(); }}>
              {value === "owner" ? "Owner" : "Admin Ops"}
            </button>
          {/each}
        {/if}
        <button onclick={() => visit(routes.pengaturan)}>Pengaturan</button>
        {#if onLogout}
          <button onclick={() => { panel = null; onLogout?.(); }}>Keluar</button>
        {/if}
      </div>
    {/if}
  </div>
</header>

<style>
  header, .title, .actions, .profile, .search {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  header {
    position: sticky;
    top: 0;
    z-index: 15;
    height: 70px;
    justify-content: space-between;
    padding: 0 3%;
    background: white;
    border-bottom: 1px solid var(--ss-line);
  }
  button { cursor: pointer; text-align: left; }
  button:hover { color: var(--ss-ocean); }
  .title { min-width: 0; gap: 8px; }
  .title strong, .profile strong {
    display: block;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .icon, .avatar { flex: none; display: grid; place-items: center; width: 38px; height: 38px; }
  .icon { position: relative; border-radius: 10px; }
  .icon:hover, .popover button:hover, [aria-pressed="true"] { background: #eff7f4; }
  .unread::after {
    content: ""; position: absolute; top: 6px; right: 7px;
    width: 10px; height: 10px; background: var(--ss-danger);
    border: 2px solid white; border-radius: 50%;
  }
  .avatar { border-radius: 50%; background: var(--ss-mint); color: var(--ss-ocean); font-weight: 700; }
  .profile { padding-left: 16px; border-left: 1px solid var(--ss-line); font-size: 13px; }
  .profile strong { max-width: 150px; }
  .search {
    width: clamp(210px, 30vw, 416px);
    height: 38px;
    border: 1px solid var(--ss-line);
    border-radius: 12px;
    padding-inline: 14px 10px;
    font-size: 13px;
    color: var(--ss-muted);
    background: #f6f9f8;
  }
  kbd { margin-left: auto; background: white; border: 1px solid var(--ss-line); padding: 2px 6px; border-radius: 6px; font-size: 11px; }
  .popover {
    position: absolute;
    right: 3%;
    top: calc(100% - 5px);
    width: min(300px, 94%);
    max-height: 70dvh;
    overflow: auto;
    background: white;
    border: 1px solid var(--ss-line);
    border-radius: 16px;
    padding: 8px;
    box-shadow: 0 12px 35px #123b4a24;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .popover button, .popover strong { display: block; padding: 10px 12px; border-radius: 9px; width: 100%; }
  small { display: block; font-weight: 400; color: var(--ss-muted); font-size: 12px; }
  .results { width: min(480px, 94%); left: 50%; transform: translateX(-50%); }
  input { width: 100%; padding: 12px; border-radius: 10px; background: #f6f9f8; font-size: 16px; }
  @media (max-width: 1140px) {
    .profile strong { max-width: 100px; }
    .actions { gap: 7px; }
    .search { width: 210px; }
  }
  @media (max-width: 900px), (min-width: 1024px) and (max-width: 1100px) {
    .search { width: 34px; flex: none; padding: 0; justify-content: center; margin-left: auto; border: 0; background: none; }
    .search span, kbd { display: none; }
    header { gap: 3px; height: 62px; }
  }
  @media (max-width: 639px) {
    .profile { padding-left: 7px; }
    .title { font-size: 14px; gap: 0; }
    .actions { gap: 2px; }
    .avatar { width: 33px; height: 33px; }
  }
</style>
