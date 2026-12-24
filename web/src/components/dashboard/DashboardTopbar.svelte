<!--
  DashboardTopbar.svelte
  Header atas halaman Dashboard dengan toggle sidebar, pencarian cepat, status simulasi, dan profil Owner.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import type { AuthSession } from "../../lib/api/auth";

  let {
    pageTitle = "Dashboard",
    searchQuery = $bindable(""),
    session = null,
    onToggleSidebar,
    onLogout,
  }: {
    pageTitle?: string;
    searchQuery?: string;
    session?: AuthSession | null;
    onToggleSidebar?: () => void;
    onLogout?: () => void;
  } = $props();

  let searchInputEl = $state<HTMLInputElement | null>(null);
  let menuOpen = $state(false);
  let menuContainerEl = $state<HTMLDivElement | null>(null);

  const userEmail = $derived(session?.user.email ?? "Mirza Khairi");
  const roleLabel = $derived(
    session?.user.role === "admin_ops" ? "Admin Ops" : "Owner"
  );
  const initials = $derived(
    (session?.user.email.slice(0, 2) ?? "MK").toUpperCase()
  );

  onMount(() => {
    function handleKeydown(event: KeyboardEvent) {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        searchInputEl?.focus();
      } else if (event.key === "Escape") {
        menuOpen = false;
      }
    }

    function handleClickOutside(event: MouseEvent) {
      if (
        menuOpen &&
        menuContainerEl &&
        !menuContainerEl.contains(event.target as Node)
      ) {
        menuOpen = false;
      }
    }

    window.addEventListener("keydown", handleKeydown);
    window.addEventListener("click", handleClickOutside);
    return () => {
      window.removeEventListener("keydown", handleKeydown);
      window.removeEventListener("click", handleClickOutside);
    };
  });
</script>

<header
  class="sticky top-0 z-20 flex h-16 shrink-0 items-center justify-between gap-4 border-b border-[#E5E7EB] bg-white px-4 sm:px-6"
>
  <!-- Left: Sidebar Toggle & Current Title -->
  <div class="flex items-center gap-3">
    <button
      type="button"
      aria-label="Ubah tampilan sidebar"
      onclick={() => onToggleSidebar?.()}
      class="flex h-8 w-8 items-center justify-center rounded-lg border border-transparent text-[#475569] transition-colors hover:border-[#E5E7EB] hover:bg-[#F8FAFC] hover:text-[#0F172A]"
    >
      <DashboardIcon name="sidebar" size={18} />
    </button>

    <div class="h-4 w-px bg-[#E5E7EB]"></div>

    <span class="text-sm font-semibold text-[#0F172A]">{pageTitle}</span>
  </div>

  <!-- Center: Search Input -->
  <div class="hidden max-w-sm flex-1 md:block">
    <label class="relative block">
      <span class="sr-only">Cari Trip atau Kasus</span>
      <span
        class="pointer-events-none absolute inset-y-0 left-3 flex items-center text-[#94A3B8]"
      >
        <DashboardIcon name="search" size={16} />
      </span>
      <input
        bind:this={searchInputEl}
        bind:value={searchQuery}
        type="search"
        placeholder="Cari Trip, Kasus..."
        class="h-9 w-full rounded-lg border border-[#E5E7EB] bg-white pr-14 pl-9 text-sm text-[#0F172A] placeholder:text-[#94A3B8] transition-colors focus:border-[#176B73] focus:outline-none"
      />
      <kbd
        class="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 rounded border border-[#E5E7EB] bg-[#F8FAFC] px-1.5 py-0.5 text-[11px] font-medium text-[#64748B]"
      >
        Ctrl K
      </kbd>
    </label>
  </div>

  <!-- Right: Mode Badge, Notification, Owner Profile -->
  <div class="flex items-center gap-2.5 sm:gap-3">
    <span
      class="inline-flex items-center gap-1.5 rounded-full border border-[#BAE6FD] bg-[#F0F9FF] px-2.5 py-1 text-xs font-medium text-[#0369A1]"
    >
      <span class="h-1.5 w-1.5 rounded-full bg-[#0284C7]"></span>
      Simulasi
    </span>

    <button
      type="button"
      aria-label="Notifikasi"
      class="relative flex h-9 w-9 items-center justify-center rounded-lg border border-transparent text-[#475569] transition-colors hover:border-[#E5E7EB] hover:bg-[#F8FAFC] hover:text-[#0F172A]"
    >
      <DashboardIcon name="bell" size={18} />
      <span
        class="absolute top-2 right-2 h-1.5 w-1.5 rounded-full bg-[#DC2626]"
      ></span>
    </button>

    <div class="hidden h-5 w-px bg-[#E5E7EB] sm:block"></div>

    <div class="relative" bind:this={menuContainerEl}>
      <button
        type="button"
        aria-expanded={menuOpen}
        aria-haspopup="menu"
        onclick={() => (menuOpen = !menuOpen)}
        class="flex items-center gap-2.5 rounded-lg px-1.5 py-1 text-left transition-colors hover:bg-[#F8FAFC]"
      >
        <span
          class="flex h-8 w-8 shrink-0 items-center justify-center rounded-full border border-[#CBD5E1] bg-[#F8FAFC] text-xs font-semibold text-[#0F172A]"
        >
          {initials}
        </span>
        <span class="hidden leading-tight sm:block">
          <span class="block max-w-[160px] truncate text-xs font-semibold text-[#0F172A]">
            {userEmail}
          </span>
          <span class="block text-[11px] text-[#64748B]">{roleLabel}</span>
        </span>
        <DashboardIcon
          name="chevron-down"
          size={14}
          class="hidden text-[#94A3B8] sm:block"
        />
      </button>

      {#if menuOpen}
        <div
          role="menu"
          class="absolute right-0 mt-2 w-56 rounded-xl border border-[#E5E7EB] bg-white p-1.5 shadow-lg"
        >
          <div class="border-b border-[#F1F5F9] px-3 py-2">
            <p class="truncate text-xs font-semibold text-[#0F172A]">
              {userEmail}
            </p>
            <p class="truncate text-[11px] text-[#64748B]">
              {session?.operator.name ?? "Seashift"} · {roleLabel}
            </p>
          </div>
          {#if onLogout}
            <button
              type="button"
              role="menuitem"
              onclick={() => {
                menuOpen = false;
                onLogout();
              }}
              class="mt-1 flex w-full cursor-pointer items-center rounded-lg px-3 py-2 text-left text-xs font-medium text-red-600 transition-colors hover:bg-red-50"
            >
              Keluar
            </button>
          {/if}
        </div>
      {/if}
    </div>
  </div>
</header>
