<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import "../../styles/dashboard.css";

  type Props = HTMLAttributes<HTMLSpanElement> & {
    tone?: "neutral" | "info" | "success" | "warning" | "danger";
    children: Snippet;
  };

  let { tone = "neutral", children, class: className, ...attributes }: Props = $props();
</script>

<span {...attributes} class={["ss-badge", className]} data-tone={tone}>
  {@render children()}
</span>

<style>
  @layer components {
    .ss-badge {
      display: inline-flex;
      align-items: center;
      gap: 0.375rem;
      max-width: 100%;
      padding: 0.25rem 0.625rem;
      border-radius: 999px;
      background: #edf1f4;
      color: #526477;
      font-size: 0.75rem;
      font-weight: 600;
      overflow-wrap: anywhere;
    }

    .ss-badge[data-tone="info"] {
      background: #e4f3f6;
      color: #20677a;
    }

    .ss-badge[data-tone="success"] {
      background: #e7f5ec;
      color: #216843;
    }

    .ss-badge[data-tone="warning"] {
      background: #fff4da;
      color: #885311;
    }

    .ss-badge[data-tone="danger"] {
      background: #ffeded;
      color: #a63737;
    }
  }
</style>
