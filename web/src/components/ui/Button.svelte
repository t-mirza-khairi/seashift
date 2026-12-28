<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";
  import "../../styles/dashboard.css";

  type Props = HTMLButtonAttributes & {
    variant?: "primary" | "secondary" | "ghost" | "danger";
    size?: "sm" | "md";
    loading?: boolean;
  };

  let {
    variant = "primary",
    size = "md",
    loading = false,
    type = "button",
    disabled = false,
    class: className,
    children,
    ...attributes
  }: Props = $props();
</script>

<button
  {...attributes}
  {type}
  class={["ss-button", className]}
  data-variant={variant}
  data-size={size}
  disabled={disabled || loading}
  aria-busy={loading || attributes["aria-busy"]}
>
  {#if loading}
    <span class="spinner" aria-hidden="true"></span>
  {/if}
  {@render children?.()}
</button>

<style>
  @layer components {
    .ss-button {
      --fill: var(--ss-ocean);
      --hover: #105860;
      --ink: var(--ss-surface);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 0.5rem;
      min-height: 42px;
      padding: 0.625rem 1rem;
      border: 1px solid transparent;
      border-radius: var(--ss-radius-control);
      background: var(--fill);
      color: var(--ink);
      box-shadow: var(--ss-shadow-control);
      font-size: 0.8125rem;
      font-weight: 600;
      cursor: pointer;
      transition: background-color var(--ss-motion), transform var(--ss-motion);
    }

    .ss-button[data-size="sm"] {
      min-height: 34px;
      padding: 0.375rem 0.75rem;
      font-size: 0.75rem;
    }

    .ss-button[data-variant="secondary"] {
      --fill: var(--ss-surface);
      --hover: #eff7f4;
      --ink: var(--ss-coastal);
      border-color: var(--ss-line);
    }

    .ss-button[data-variant="ghost"] {
      --fill: transparent;
      --hover: var(--ss-mint);
      --ink: var(--ss-ocean);
      box-shadow: none;
    }

    .ss-button[data-variant="danger"] {
      --fill: #ad3737;
      --hover: #902d2d;
    }

    .ss-button:enabled:hover {
      background-color: var(--hover);
    }

    .ss-button:disabled {
      opacity: 0.65;
      cursor: not-allowed;
    }

    .ss-button[aria-busy="true"] {
      cursor: progress;
    }

    .spinner {
      width: 1em;
      height: 1em;
      flex: none;
      border: 2px solid currentColor;
      border-right-color: transparent;
      border-radius: 50%;
    }

    @media (prefers-reduced-motion: no-preference) {
      .ss-button:enabled:active {
        transform: translateY(1px);
      }

      .spinner {
        animation: spin 700ms linear infinite;
      }
    }

    @keyframes spin {
      to { transform: rotate(360deg); }
    }
  }
</style>
