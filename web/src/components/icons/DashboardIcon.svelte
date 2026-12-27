<!--
  DashboardIcon.svelte
  Kumpulan ikon SVG garis tipis (stroke 1.5) terpusat untuk halaman Dashboard Seashift.
-->
<script lang="ts">
  export type DashboardIconName =
    | "dashboard"
    | "agent"
    | "approval"
    | "ship"
    | "layers"
    | "weather"
    | "outbox"
    | "finance"
    | "settings"
    | "building"
    | "sidebar"
    | "search"
    | "bell"
    | "chevron-down"
    | "chevron-right"
    | "plus"
    | "storm"
    | "waves"
    | "wind"
    | "alert"
    | "users"
    | "arrow-up-right"
    | "check"
    | "clock"
    | "calendar"
    | "upload"
    | "compass"
    | "map-pin"
    | "document"
    | "close";

  let {
    name,
    size = 18,
    class: className = "",
  }: {
    name: DashboardIconName;
    size?: number;
    class?: string;
  } = $props();
</script>

<svg
  xmlns="http://www.w3.org/2000/svg"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.6"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  class="shrink-0 {className}"
>
  {#if name === "dashboard"}
    <rect x="3" y="3" width="7" height="7" rx="1.5" />
    <rect x="14" y="3" width="7" height="7" rx="1.5" />
    <rect x="3" y="14" width="7" height="7" rx="1.5" />
    <rect x="14" y="14" width="7" height="7" rx="1.5" />
  {:else if name === "agent"}
    <rect x="4" y="4" width="16" height="16" rx="3" />
    <path d="M9 9h6v6H9z" />
    <path d="M9 2v2M15 2v2M9 20v2M15 20v2M2 9h2M2 15h2M20 9h2M20 15h2" />
  {:else if name === "approval"}
    <rect x="5" y="3" width="14" height="18" rx="2" />
    <path d="M9 3v2h6V3" />
    <path d="m9 13 2 2 4-4" />
  {:else if name === "ship"}
    <path d="M2 20c1.5 1 3.5 1 5 0 1.5 1 3.5 1 5 0 1.5 1 3.5 1 5 0 1.5 1 3.5 1 5 0" />
    <path d="M4 17 3 12h18l-1 5" />
    <path d="M7 12V7h10v5" />
    <path d="M12 7V4" />
  {:else if name === "layers"}
    <path d="m12 3 9 4.5-9 4.5-9-4.5L12 3Z" />
    <path d="m3 12 9 4.5 9-4.5" />
    <path d="m3 16.5 9 4.5 9-4.5" />
  {:else if name === "weather"}
    <path d="M17.5 19H7a4.5 4.5 0 0 1-.4-8.98A6 6 0 0 1 18.2 8.5a4 4 0 0 1-.7 10.5Z" />
  {:else if name === "outbox"}
    <rect x="3" y="5" width="18" height="14" rx="2" />
    <path d="m3 7 9 6 9-6" />
  {:else if name === "finance"}
    <rect x="3" y="6" width="18" height="13" rx="2" />
    <path d="M16 12.5h5" />
    <path d="M3 10h18" />
  {:else if name === "settings"}
    <path d="M4 6h16M4 12h16M4 18h16" />
    <circle cx="9" cy="6" r="2" fill="white" />
    <circle cx="15" cy="12" r="2" fill="white" />
    <circle cx="10" cy="18" r="2" fill="white" />
  {:else if name === "building"}
    <rect x="4" y="3" width="16" height="18" rx="1.5" />
    <path d="M9 7h1M14 7h1M9 11h1M14 11h1M9 15h1M14 15h1M10 21v-3h4v3" />
  {:else if name === "sidebar"}
    <rect x="3" y="4" width="18" height="16" rx="2" />
    <path d="M9 4v16" />
  {:else if name === "search"}
    <circle cx="11" cy="11" r="7" />
    <path d="m20 20-3.5-3.5" />
  {:else if name === "bell"}
    <path d="M6 8a6 6 0 0 1 12 0c0 7 3 8 3 8H3s3-1 3-8" />
    <path d="M10.3 20a2 2 0 0 0 3.4 0" />
  {:else if name === "chevron-down"}
    <path d="m6 9 6 6 6-6" />
  {:else if name === "chevron-right"}
    <path d="m9 6 6 6-6 6" />
  {:else if name === "plus"}
    <path d="M12 5v14M5 12h14" />
  {:else if name === "storm"}
    <path d="M17.5 16H7a4.5 4.5 0 0 1-.4-8.98A6 6 0 0 1 18.2 5.5a4 4 0 0 1-.7 10.5Z" />
    <path d="m13 13-2 4h3l-2 4" />
  {:else if name === "waves"}
    <path d="M2 8c1.5-1.5 3.5-1.5 5 0s3.5 1.5 5 0 3.5-1.5 5 0 3.5 1.5 5 0" />
    <path d="M2 14c1.5-1.5 3.5-1.5 5 0s3.5 1.5 5 0 3.5-1.5 5 0 3.5 1.5 5 0" />
  {:else if name === "wind"}
    <path d="M3 8h11a2 2 0 1 0-2-2" />
    <path d="M3 12h15a2.5 2.5 0 1 1-2.5 2.5" />
    <path d="M3 16h8a2 2 0 1 1-2 2" />
  {:else if name === "alert"}
    <path d="M10.3 4.3 2.5 18a2 2 0 0 0 1.7 3h15.6a2 2 0 0 0 1.7-3L13.7 4.3a2 2 0 0 0-3.4 0Z" />
    <path d="M12 9v4" />
    <path d="M12 17h.01" />
  {:else if name === "users"}
    <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
    <circle cx="9" cy="7" r="3.5" />
    <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
    <path d="M16 3.5a3.5 3.5 0 0 1 0 7" />
  {:else if name === "arrow-up-right"}
    <path d="M7 17 17 7" />
    <path d="M8 7h9v9" />
  {:else if name === "check"}
    <path d="m5 12 5 5L20 7" />
  {:else if name === "clock"}
    <circle cx="12" cy="12" r="9" />
    <path d="M12 7v5l3 2" />
  {:else if name === "calendar"}
    <rect x="3" y="4" width="18" height="18" rx="2" />
    <path d="M16 2v4M8 2v4M3 10h18" />
  {:else if name === "upload"}
    <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
    <path d="m17 8-5-5-5 5" />
    <path d="M12 3v12" />
  {:else if name === "compass"}
    <circle cx="12" cy="12" r="9" />
    <polygon points="16.24 7.76 14.12 14.12 7.76 16.24 9.88 9.88 16.24 7.76" />
  {:else if name === "map-pin"}
    <path d="M12 21s-6-5.3-6-10a6 6 0 1 1 12 0c0 4.7-6 10-6 10Z" />
    <circle cx="12" cy="11" r="2.2" />
  {:else if name === "document"}
    <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5Z" />
    <path d="M14 3v5h5" />
    <path d="M9 13h6M9 17h4" />
  {:else if name === "close"}
    <path d="M18 6 6 18M6 6l12 12" />
  {/if}
</svg>
