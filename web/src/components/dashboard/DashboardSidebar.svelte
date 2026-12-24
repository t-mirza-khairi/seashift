<!--
  DashboardSidebar.svelte
  Navigasi samping berwarna putih bersih untuk workspace Operator Seashift.
-->
<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import { SIDEBAR_GROUPS } from "./dashboardData";

  let {
    activeNav = "dashboard",
    collapsed = false,
    mobileOpen = false,
    onNavigate,
    onSelectNav,
    onCloseMobile,
  }: {
    activeNav?: string;
    collapsed?: boolean;
    mobileOpen?: boolean;
    onNavigate?: (path: string) => void;
    onSelectNav?: (id: string) => void;
    onCloseMobile?: () => void;
  } = $props();

  let expandedMenus = $state<Record<string, boolean>>({});

  function toggleMenu(id: string) {
    expandedMenus[id] = !expandedMenus[id];
  }

  function handleSelect(id: string) {
    onSelectNav?.(id);
    onCloseMobile?.();
  }
</script>

{#if mobileOpen}
  <button
    type="button"
    aria-label="Tutup navigasi"
    onclick={() => onCloseMobile?.()}
    class="fixed inset-0 z-30 bg-slate-900/20 lg:hidden"
  ></button>
{/if}

<aside
  class="fixed inset-y-0 left-0 z-40 flex flex-col border-r border-[#E5E7EB] bg-white transition-all duration-200 lg:static lg:z-auto {mobileOpen
    ? 'translate-x-0'
    : '-translate-x-full lg:translate-x-0'} {collapsed ? 'w-[72px]' : 'w-[248px]'}"
>
  <!-- Brand Header -->
  <div
    class="flex h-16 shrink-0 items-center justify-between border-b border-[#E5E7EB] px-4"
  >
    <a
      href="/"
      onclick={(e) => {
        if (onNavigate) {
          e.preventDefault();
          onNavigate("/");
        }
        onCloseMobile?.();
      }}
      aria-label="Beranda Seashift"
      class="flex items-center gap-2.5 overflow-hidden transition-opacity hover:opacity-85"
    >
      <img
        src="/images/logo-seashift.png"
        alt="Logo Seashift"
        width="28"
        height="28"
        class="h-7 w-7 shrink-0 object-contain"
      />
      {#if !collapsed}
        <span class="truncate text-base font-bold tracking-tight text-[#0F172A]">
          Seashift
        </span>
      {/if}
    </a>

    <button
      type="button"
      aria-label="Tutup menu"
      onclick={() => onCloseMobile?.()}
      class="rounded-md p-1.5 text-[#64748B] hover:bg-[#F1F5F9] hover:text-[#0F172A] lg:hidden"
    >
      <DashboardIcon name="close" size={18} />
    </button>
  </div>

  <!-- Navigation Scroll Area -->
  <nav aria-label="Menu utama" class="flex-1 overflow-y-auto px-3 py-4">
    <!-- Dashboard Root Item -->
    <button
      type="button"
      onclick={() => handleSelect("dashboard")}
      title={collapsed ? "Dashboard" : undefined}
      class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm transition-colors {activeNav ===
      'dashboard'
        ? 'bg-[#F0F7F7] font-semibold text-[#176B73]'
        : 'font-medium text-[#475569] hover:bg-[#F8FAFC] hover:text-[#0F172A]'} {collapsed
        ? 'justify-center'
        : ''}"
    >
      <DashboardIcon name="dashboard" size={18} />
      {#if !collapsed}
        <span class="truncate">Dashboard</span>
      {/if}
    </button>

    {#each SIDEBAR_GROUPS as group}
      <div class="mt-6">
        {#if !collapsed}
          <p
            class="mb-1.5 px-2.5 text-[11px] font-semibold tracking-wider text-[#94A3B8] uppercase"
          >
            {group.label}
          </p>
        {:else}
          <div class="mx-2 mb-2 border-t border-[#F1F5F9]"></div>
        {/if}

        <ul class="space-y-0.5">
          {#each group.items as item (item.id)}
            <li>
              <button
                type="button"
                onclick={() =>
                  item.children?.length && !collapsed
                    ? toggleMenu(item.id)
                    : handleSelect(item.id)}
                title={collapsed ? item.label : undefined}
                class="flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-sm transition-colors {activeNav ===
                item.id
                  ? 'bg-[#F0F7F7] font-semibold text-[#176B73]'
                  : 'font-medium text-[#475569] hover:bg-[#F8FAFC] hover:text-[#0F172A]'} {collapsed
                  ? 'justify-center'
                  : ''}"
              >
                <span class="flex min-w-0 items-center gap-2.5">
                  <DashboardIcon name={item.icon} size={18} />
                  {#if !collapsed}
                    <span class="truncate">{item.label}</span>
                  {/if}
                </span>

                {#if !collapsed}
                  {#if item.badge !== undefined}
                    <span
                      class="ml-2 inline-flex min-w-[20px] items-center justify-center rounded-md border border-[#E2E8F0] bg-[#F8FAFC] px-1.5 py-0.5 text-[11px] font-semibold text-[#334155] tabular-nums"
                    >
                      {item.badge}
                    </span>
                  {:else if item.children?.length}
                    <DashboardIcon
                      name="chevron-down"
                      size={15}
                      class="text-[#94A3B8] transition-transform duration-150 {expandedMenus[
                        item.id
                      ]
                        ? 'rotate-180'
                        : ''}"
                    />
                  {/if}
                {/if}
              </button>

              {#if item.children?.length && expandedMenus[item.id] && !collapsed}
                <ul class="mt-0.5 ml-5 space-y-0.5 border-l border-[#E5E7EB] pl-3">
                  {#each item.children as child (child.id)}
                    <li>
                      <button
                        type="button"
                        onclick={() => handleSelect(child.id)}
                        class="block w-full rounded-md px-2 py-1.5 text-left text-xs transition-colors {activeNav ===
                        child.id
                          ? 'bg-[#F0F7F7] font-semibold text-[#176B73]'
                          : 'font-medium text-[#64748B] hover:bg-[#F8FAFC] hover:text-[#0F172A]'}"
                      >
                        {child.label}
                      </button>
                    </li>
                  {/each}
                </ul>
              {/if}
            </li>
          {/each}
        </ul>
      </div>
    {/each}
  </nav>

  <!-- Bottom Settings & Operator Identity -->
  <div class="shrink-0 border-t border-[#E5E7EB] p-3">
    <button
      type="button"
      onclick={() => handleSelect("pengaturan")}
      title={collapsed ? "Pengaturan" : undefined}
      class="flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm font-medium text-[#475569] transition-colors hover:bg-[#F8FAFC] hover:text-[#0F172A] {collapsed
        ? 'justify-center'
        : ''}"
    >
      <DashboardIcon name="settings" size={18} />
      {#if !collapsed}
        <span>Pengaturan</span>
      {/if}
    </button>

    <div
      class="mt-2 flex items-center gap-2.5 rounded-lg border border-[#E5E7EB] bg-white px-2.5 py-2 {collapsed
        ? 'justify-center'
        : ''}"
    >
      <div
        class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#E5E7EB] bg-[#F8FAFC] text-[#475569]"
      >
        <DashboardIcon name="building" size={16} />
      </div>
      {#if !collapsed}
        <div class="min-w-0 leading-tight">
          <p class="truncate text-xs font-semibold text-[#0F172A]">
            Sabang Explorer
          </p>
          <p class="mt-0.5 truncate text-[11px] text-[#64748B]">Sabang, Aceh</p>
        </div>
      {/if}
    </div>
  </div>
</aside>
