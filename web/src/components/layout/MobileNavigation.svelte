<script lang="ts">
  import DashboardIcon, { type DashboardIconName } from "../icons/DashboardIcon.svelte";
  import { follow, routes } from "../../lib/config/navigation";

  let { active, onNavigate, onOpen }: {
    active: string;
    onNavigate: (path: string) => void;
    onOpen: () => void;
  } = $props();

  const links: [string, DashboardIconName, string][] = [
    ["dashboard", "dashboard", "Beranda"],
    ["daftar-trip", "ship", "Trip"],
    ["pusat-ai", "agent", "PakCek AI AI"],
  ];
</script>

<nav aria-label="Navigasi ponsel">
  {#each links as [id, icon, label]}
    <a href={routes[id]} aria-current={active === id ? "page" : undefined} onclick={(e) => follow(e, onNavigate)}>
      <span><DashboardIcon name={icon} size={20} /></span>{label}
    </a>
  {/each}
  <button onclick={onOpen} class={{ current: !links.some(([id]) => id === active) }} aria-haspopup="dialog">
    <span><DashboardIcon name="layers" size={20} /></span>Menu
  </button>
</nav>

<style>
  nav {
    position: fixed;
    inset: auto 0 0;
    z-index: 20;
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    padding: 6px 4px calc(6px + env(safe-area-inset-bottom));
    background: white;
    border-top: 1px solid var(--ss-line);
    box-shadow: 0 -8px 24px #123b4a0b;
  }
  a, button {
    display: grid;
    place-items: center;
    gap: 3px;
    padding: 5px;
    color: var(--ss-muted);
    font-size: 11px;
    font-weight: 500;
    cursor: pointer;
  }
  span { padding: 4px 14px; border-radius: 15px; }
  [aria-current], .current { color: var(--ss-ocean); font-weight: 700; }
  [aria-current] span, .current span { background: var(--ss-mint); }
  @media (min-width: 761px) { nav { display: none; } }
</style>
