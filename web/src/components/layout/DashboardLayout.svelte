<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { MediaQuery } from "svelte/reactivity";
  import type { AuthSession, UserRole } from "../../lib/api/auth";
  import type { NotificationItem, SearchEntry } from "../../lib/types/dashboard";
  import "../../styles/dashboard.css";
  import DashboardSidebar from "./DashboardSidebar.svelte";
  import DashboardTopbar from "./DashboardTopbar.svelte";
  import MobileNavigation from "./MobileNavigation.svelte";
  import type { NavGroup } from "../dashboard/dashboardData";

  let {
    children,
    session,
    active,
    title,
    groups,
    role,
    searchEntries = [],
    notifications = [],
    onNavigate,
    onLogout,
    demoBar,
  }: {
    children: Snippet;
    session: AuthSession | null;
    active: string;
    title: string;
    groups: NavGroup[];
    role: UserRole;
    searchEntries?: SearchEntry[];
    notifications?: NotificationItem[];
    onNavigate: (path: string) => void;
    onLogout?: () => void;
    demoBar?: Snippet;
  } = $props();

  const desktop = new MediaQuery("(min-width: 1024px)");
  const preference = "seashift.sidebar.collapsed";
  let collapsed = $state(false);
  let drawer = $state<HTMLDialogElement>();
  let main: HTMLElement;
  const operator = $derived(session?.operator.name ?? "Operator");

  onMount(() => {
    try {
      collapsed = localStorage.getItem(preference) === "true";
    } catch {
      // Browser privat tetap dapat memakai menu selama sesi ini.
    }
  });

  function setCollapsed(value: boolean) {
    collapsed = value;
    try {
      localStorage.setItem(preference, String(value));
    } catch {
      // Preferensi hanya disimpan dalam memori jika penyimpanan diblokir.
    }
  }

  function navigate(path: string) {
    drawer?.close();
    onNavigate(path);
    main.focus({ preventScroll: true });
  }

  function toggle() {
    if (desktop.current) setCollapsed(!collapsed);
    else drawer?.showModal();
  }
</script>

<div class={["ss-dashboard", "layout", { compact: desktop.current && collapsed }]}>
  {#if desktop.current}
    <div class="sidebar">
      <DashboardSidebar {groups} {active} {operator} {collapsed} onExpand={() => setCollapsed(false)} onNavigate={navigate} />
    </div>
  {:else}
    <dialog bind:this={drawer} aria-label="Navigasi dashboard" closedby="any">
      <DashboardSidebar {groups} {active} {operator} collapsed={false}
        onClose={() => drawer?.close()} onExpand={() => {}} onNavigate={navigate} />
    </dialog>
    <MobileNavigation {active} onNavigate={navigate} onOpen={toggle} />
  {/if}
  <DashboardTopbar
    {title}
    {session}
    {role}
    {searchEntries}
    {notifications}
    {onLogout}
    onToggle={toggle}
    onNavigate={navigate}
  />
  {@render demoBar?.()}
  <main bind:this={main} tabindex="-1">
    {@render children()}
  </main>
</div>

<style>
  .layout { --sidebar: 240px; padding-left: var(--sidebar); min-height: 100dvh; }
  .compact { --sidebar: 78px; }
  .sidebar { position: fixed; inset: 0 auto 0 0; width: var(--sidebar); }
  main { width: 94%; max-width: 1480px; padding: 26px 0 32px; margin-inline: auto; outline: none; }
  dialog { margin: 0; border: 0; padding: 0; width: min(272px, 87vw); max-height: 100dvh; }
  dialog::backdrop { background: #123b4a77; }
  :global(body:has(.ss-dashboard dialog[open])) { overflow: hidden; }
  @media (max-width: 1023px) {
    .layout { --sidebar: 0px; }
  }
  @media (max-width: 760px) {
    main { width: 92%; padding-block: 18px calc(92px + env(safe-area-inset-bottom)); }
  }
</style>
