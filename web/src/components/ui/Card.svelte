<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import "../../styles/dashboard.css";

  type Props = {
    variant?: "panel" | "agent" | "metric";
    tone?: "neutral" | "danger" | "info" | "warning";
    class?: HTMLButtonAttributes["class"];
    children: Snippet;
    onclick?: HTMLButtonAttributes["onclick"];
  };

  let {
    variant = "panel",
    tone = "neutral",
    class: className,
    children,
    onclick,
  }: Props = $props();
</script>

{#snippet content()}
  {#if variant === "metric"}
    <svg
      class="wave"
      viewBox="0 0 180 56"
      preserveAspectRatio="none"
      fill="currentColor"
      aria-hidden="true"
    >
      <path opacity=".1" d="M0 56C66 54 81 10 128 18Q160 23 180 0V56Z" />
      <path fill="none" stroke="currentColor" opacity=".2" d="M4 56C54 53 93 4 130 12Q167 17 183 -8" />
      <path opacity=".14" d="M36 56C98 50 87 26 138 28Q160 29 180 15V56Z" />
      <path opacity=".19" d="M86 56C133 35 151 49 180 27V56Z" />
    </svg>
  {/if}
  {@render children()}
{/snippet}

<!-- Gunakan panel tanpa onclick jika isinya memiliki tombol atau tautan sendiri. -->
{#if onclick}
  <button type="button" {onclick} class={["ss-card", className]} data-variant={variant} data-tone={tone}>
    {@render content()}
  </button>
{:else}
  <div class={["ss-card", className]} data-variant={variant} data-tone={tone}>
    {@render content()}
  </div>
{/if}

<style>
  @layer components {
    .ss-card {
      min-width: 0;
      padding: 1.25rem;
      background: var(--ss-surface);
      color: var(--ss-coastal);
      border: 1px solid var(--ss-line);
      border-radius: var(--ss-radius-card);
      box-shadow: var(--ss-shadow-card);
    }

    button.ss-card {
      cursor: pointer;
      text-align: left;
      transition: transform var(--ss-motion), border-color var(--ss-motion);
    }

    .ss-card[data-variant="agent"] {
      background: radial-gradient(ellipse at top left, #e4f5ef, transparent 62%), var(--ss-surface);
    }

    .ss-card[data-variant="metric"] {
      --accent: var(--ss-ocean);
      --tint: #e0f4ef;
      position: relative;
      isolation: isolate;
      overflow: hidden;
      min-height: 112px;
      border-radius: 20px 20px 34px 20px;
      border-color: color-mix(in srgb, var(--accent) 15%, white);
      background: linear-gradient(115deg, white 12%, var(--tint));
      box-shadow: inset 0 2px #ffffffc9,
        0 3px 1px -1px color-mix(in srgb, var(--accent) 17%, white),
        0 10px 20px -10px color-mix(in srgb, var(--accent) 32%, transparent);
    }

    .ss-card[data-tone="danger"] {
      --accent: var(--ss-danger);
      --tint: #ffe7e2;
    }

    .ss-card[data-tone="info"] {
      --accent: var(--ss-info);
      --tint: #e0f1fa;
    }

    .ss-card[data-tone="warning"] {
      --accent: #bc770f;
      --tint: #fff0cc;
    }

    .wave {
      position: absolute;
      right: 0;
      bottom: -1px;
      z-index: -1;
      width: 57%;
      height: 49%;
      color: var(--accent);
      pointer-events: none;
      transform-origin: bottom right;
      transition: transform var(--ss-motion);
    }

    @media (hover: hover) {
      button.ss-card:hover {
        border-color: var(--accent, var(--ss-aqua));
      }
    }

    @media (hover: hover) and (prefers-reduced-motion: no-preference) {
      button.ss-card:hover {
        transform: translateY(-3px);
      }

      button.ss-card:hover .wave {
        transform: scale(1.1, 1.18);
      }
    }

    @media (max-width: 520px) {
      .ss-card {
        padding: 1rem;
      }

      .ss-card[data-variant="metric"] {
        min-height: 104px;
        padding: 0.75rem;
        border-radius: 17px 17px 29px 17px;
      }

      .wave {
        width: 66%;
        height: 32%;
      }
    }
  }
</style>
