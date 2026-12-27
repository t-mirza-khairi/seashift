<script lang="ts">
  import DashboardIcon from "../icons/DashboardIcon.svelte";
  import type { NavGroup, NavItem } from "../dashboard/dashboardData";
  import { dashboard, settings, routes, follow } from "../../lib/config/navigation";

  let { groups, active, collapsed, operator, onNavigate, onExpand, onClose }: {
    groups: NavGroup[];
    active: string;
    collapsed: boolean;
    operator: string;
    onNavigate: (path: string) => void;
    onExpand: () => void;
    onClose?: () => void;
  } = $props();

  let expanded = $derived(
    groups.flatMap(group => group.items)
      .find(item => item.children?.some(child => child.id === active))?.id
  );

  function toggle(id: string) {
    const opening = collapsed || expanded !== id;
    if (collapsed) onExpand();
    expanded = opening ? id : undefined;
  }

  function isOpen(id: string) {
    return expanded === id && !collapsed;
  }
</script>

{#snippet link(item: NavItem)}
  <a href={routes[item.id]} onclick={(e) => follow(e, onNavigate)}
    aria-current={active === item.id ? "page" : undefined}
    title={collapsed ? item.label : undefined} class={{ ai: item.id === "pusat-ai" }}>
    <DashboardIcon name={item.icon} size={20} />
    <span class={{ "sr-only": collapsed }}>{item.label}</span>
    {#if item.badge}
      <span class={["count", { waiting: item.id !== "pusat-ai" }]}>{item.badge}</span>
    {/if}
  </a>
{/snippet}

<aside class={{ collapsed }} aria-label="Menu dashboard">
  <div class="brand">
    <a
      class="brand-link"
      href="/"
      onclick={(e) => follow(e, onNavigate)}
      title={collapsed ? "Seashift" : undefined}
    >
      <img
        src="/images/logo-seashift.png"
        alt="Logo Seashift"
        width="36"
        height="36"
        decoding="async"
        class="brand-logo"
      />
      <span class={{ "sr-only": collapsed }}>Seashift</span>
    </a>
    {#if onClose}
      <button class="close" onclick={onClose} aria-label="Tutup menu"><DashboardIcon name="close" /></button>
    {/if}
  </div>
  <nav aria-label="Navigasi utama">
    {@render link(dashboard)}
    {#each groups as group (group.label)}
      <div class="group">
        <h2 class={{ "sr-only": collapsed }}>{group.label}</h2>
        {#each group.items as item (item.id)}
          {#if item.children}
            <button class={{ parentActive: item.children.some(child => child.id === active) }}
              title={collapsed ? item.label : undefined}
              aria-expanded={isOpen(item.id)} aria-controls={"sub-" + item.id}
              onclick={() => toggle(item.id)}>
              <DashboardIcon name={item.icon} size={20} />
              <span class={{ "sr-only": collapsed }}>{item.label}</span>
              {#if !collapsed}
                <span class="arrow"><DashboardIcon name="chevron-down" size={16} /></span>
              {/if}
            </button>
            <div class={["sub", { open: isOpen(item.id) }]} id={"sub-" + item.id} inert={!isOpen(item.id)}>
              <div>
                {#each item.children as child (child.id)}
                  <a href={routes[child.id]} onclick={(e) => follow(e, onNavigate)}
                    aria-current={active === child.id ? "page" : undefined}>{child.label}</a>
                {/each}
              </div>
            </div>
          {:else}
            {@render link(item)}
          {/if}
        {/each}
      </div>
    {/each}
  </nav>
  <div class="bottom">
    {@render link(settings)}
    <div class="org" title={operator}>
      <DashboardIcon name="building" size={20} />
      <div class={{ "sr-only": collapsed }}><strong>{operator}</strong><small>Operator</small></div>
    </div>
  </div>
</aside>

<style>
  aside {
    display: flex;
    flex-direction: column;
    height: 100dvh;
    padding: 0 15px max(16px, env(safe-area-inset-bottom));
    background: var(--ss-coastal);
    color: white;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: #346373 transparent;
  }

  .brand, .org, a, button {
    display: flex;
    align-items: center;
    gap: 11px;
  }

  .brand {
    padding: 22px 10px;
    font-weight: 700;
    font-size: 24px;
    letter-spacing: -1px;
  }

  .brand-logo {
    width: 36px;
    height: 36px;
    flex-shrink: 0;
    object-fit: contain;
    padding: 4px;
    border-radius: 10px;
    background: #faf9f4;
  }

  .brand-link {
    width: auto;
    min-height: auto;
    padding: 0;
    margin: 0;
    color: inherit;
    font-size: inherit;
    font-weight: inherit;
    letter-spacing: inherit;
    text-decoration: none;
  }

  .brand-link:hover {
    background: transparent;
    opacity: 0.9;
  }

  a, button {
    position: relative;
    width: 100%;
    color: #d6e6e8;
    font-size: 13.5px;
    font-weight: 500;
    text-align: left;
    min-height: 43px;
    padding: 10px 13px;
    margin-bottom: 3px;
    border-radius: 10px;
    cursor: pointer;
    transition: background-color var(--ss-motion);
  }

  .close { width: auto; margin-left: auto; }
  a:focus-visible, button:focus-visible { outline-color: #83dfcd; }
  a:hover, button:hover, .parentActive, button[aria-expanded="true"] {
    color: white;
    background: #ffffff12;
  }

  [aria-current], [aria-current]:hover, .collapsed .parentActive {
    background: var(--ss-ocean);
    color: white;
    font-weight: 600;
  }

  .ai :global(svg) { color: #79ded1; }
  .ai[aria-current] { background: linear-gradient(107deg, #187c82, #205567); }
  .count {
    margin-left: auto;
    min-width: 21px;
    padding: 2px 5px;
    border-radius: 7px;
    font-size: 11px;
    text-align: center;
    background: #c2ede4;
    color: var(--ss-coastal);
    font-weight: 700;
  }

  .waiting { background: #ffe4ad; color: #744810; }
  h2:not(.sr-only) {
    padding: 17px 12px 8px;
    color: #9cbec4;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 1.45px;
    text-transform: uppercase;
  }

  .arrow { margin-left: auto; transition: transform var(--ss-motion); }
  [aria-expanded="true"] .arrow { transform: rotate(180deg); }
  .sub { display: grid; grid-template-rows: 0fr; transition: grid-template-rows var(--ss-motion); }
  .sub.open { grid-template-rows: 1fr; }
  .sub > div { min-height: 0; overflow: hidden; margin-left: 22px; padding-left: 10px; border-left: 1px solid #ffffff25; }
  .sub a { min-height: 38px; font-size: 13px; padding: 7px 12px; outline-offset: -2px; }
  .bottom { margin-top: auto; padding-top: 15px; }
  .org { margin-top: 12px; border-top: 1px solid #ffffff25; padding: 16px 12px 0; font-size: 13px; overflow-wrap: anywhere; }
  .org small { display: block; color: #b2ccd3; }
  .org :global(svg) { box-sizing: content-box; padding: 8px; border-radius: 10px; background: #ffffff14; color: #96d6ca; }
  .collapsed { padding-inline: 10px; }
  .collapsed :is(a, button, .org, .brand) { justify-content: center; padding-inline: 0; }
  .collapsed .group { margin-top: 16px; }
  .collapsed .count { position: absolute; top: 0; right: 0; font-size: 10px; min-width: 16px; padding: 0 3px; }

  @media (max-height: 800px) {
    .brand { padding-block: 15px; }
    h2:not(.sr-only) { padding-top: 10px; }
    nav > a, .group > a, button { min-height: 39px; padding-block: 8px; }
  }
</style>
