<script lang="ts" module>
  export type BadgeTone = "neutral" | "info" | "success" | "warning" | "danger";
  /** Bentuk ikon status. Empat tahap progres dipakai untuk siklus hidup Kasus. */
  export type BadgeGlyph =
    | "dot"
    | "draft"
    | "quarter"
    | "half"
    | "three-quarter"
    | "done"
    | "pending"
    | "alert"
    | "rejected"
    /** Kategori peringatan gelombang BMKG. Tingkatnya dibawa warna dan teks. */
    | "wave";

  const TONE_GLYPH: Record<BadgeTone, BadgeGlyph> = {
    // Titik kecil, bukan lingkaran kosong, supaya tidak tertukar dengan tombol radio.
    neutral: "dot",
    info: "dot",
    success: "done",
    warning: "pending",
    danger: "alert",
  };
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import "../../styles/dashboard.css";

  type Props = HTMLAttributes<HTMLSpanElement> & {
    tone?: BadgeTone;
    /** Tanpa ini, ikon mengikuti tone. */
    glyph?: BadgeGlyph;
    children: Snippet;
  };

  let { tone = "neutral", glyph, children, class: className, ...attributes }: Props = $props();

  const shape = $derived(glyph ?? TONE_GLYPH[tone]);
  /* Status (keadaan yang berubah) tampil sebagai kapsul penuh berikon.
     Label berikon titik adalah kategori atau keterangan, jadi tampil sebagai tag yang tenang. */
  const kind = $derived(shape === "dot" ? "tag" : "status");
</script>

<span {...attributes} class={["ss-badge", className]} data-tone={tone} data-glyph={shape} data-kind={kind}>
  {#if kind === "status"}
  <span class="knob" aria-hidden="true">
    <svg width="11" height="11" viewBox="0 0 14 14">
      {#if shape === "done"}
        <path d="M3.4 7.3 5.9 9.7l4.7-5" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" />
      {:else if shape === "alert"}
        <path d="M7 3v4.6" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
        <circle cx="7" cy="10.6" r="1.15" fill="currentColor" />
      {:else if shape === "rejected"}
        <path d="m4 4 6 6m0-6-6 6" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" />
      {:else if shape === "wave"}
        <path d="M1.8 5.2q1.3-1.6 2.6 0t2.6 0 2.6 0 2.6 0M1.8 9.4q1.3-1.6 2.6 0t2.6 0 2.6 0 2.6 0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
      {:else if shape === "dot"}
        <circle cx="7" cy="7" r="3" fill="currentColor" />
      {:else if shape === "draft"}
        <path d="M9.3 2.6 11.4 4.7 5.2 10.9 2.6 11.4l.5-2.6z" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" />
      {:else if shape === "pending"}
        <circle cx="7" cy="7" r="5.2" fill="none" stroke="currentColor" stroke-width="1.6" />
        <path d="M7 4.3V7l1.9 1.3" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
      {:else}
        <circle cx="7" cy="7" r="5.4" fill="none" stroke="currentColor" stroke-width="1.5" />
        {#if shape === "quarter"}
          <path d="M7 7V3.4A3.6 3.6 0 0 1 10.6 7z" fill="currentColor" />
        {:else if shape === "half"}
          <path d="M7 3.4a3.6 3.6 0 0 1 0 7.2z" fill="currentColor" />
        {:else if shape === "three-quarter"}
          <path d="M7 7V3.4A3.6 3.6 0 1 1 3.4 7z" fill="currentColor" />
        {/if}
      {/if}
    </svg>
  </span>
  {/if}
  <span class="label">{@render children()}</span>
</span>

<style>
  @layer components {
    /* Dua jenis label:
       - status: kapsul berwarna penuh, teks putih, bulatan putih berikon di kiri.
       - tag: kotak membulat berwarna tipis tanpa ikon, untuk kategori dan keterangan.
       Keduanya setinggi 22px, tidak pernah turun baris, dan tidak menyusut di baris flex. */
    .ss-badge {
      --fill: var(--ss-neutral);
      display: inline-flex;
      flex: none;
      align-items: center;
      gap: 0.375rem;
      box-sizing: border-box;
      max-width: 100%;
      height: 1.375rem;
      vertical-align: middle;
      font-size: 0.75rem;
      /* Cukup tinggi untuk ekor huruf g, j, p, karena label memotong teks yang meluber. */
      line-height: 1.125rem;
      white-space: nowrap;
    }

    .label {
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .ss-badge[data-kind="status"] {
      padding: 0 0.625rem 0 0.1875rem;
      border-radius: 999px;
      background: var(--fill);
      box-shadow:
        inset 0 1px 0 rgb(255 255 255 / 0.22),
        inset 0 -1px 0 rgb(0 0 0 / 0.14);
      color: #fff;
      font-weight: 600;
    }

    .ss-badge[data-kind="tag"] {
      padding: 0 0.5rem;
      border: 1px solid color-mix(in srgb, var(--fill) 22%, white);
      border-radius: 0.375rem;
      background: color-mix(in srgb, var(--fill) 8%, white);
      color: color-mix(in srgb, var(--fill) 82%, black);
      font-weight: 500;
    }

    .knob {
      display: grid;
      flex: none;
      place-items: center;
      width: 1rem;
      height: 1rem;
      border-radius: 50%;
      background: #fff;
      color: var(--fill);
    }

    .ss-badge[data-tone="info"] { --fill: var(--ss-info); }
    .ss-badge[data-tone="success"] { --fill: var(--ss-success); }
    /* Kuning token (#d99a26) hanya 2,4:1 dengan teks putih, jadi dipakai versi gelapnya. */
    .ss-badge[data-tone="warning"] { --fill: #a8650a; }
    .ss-badge[data-tone="danger"] { --fill: var(--ss-danger); }

    /* Tahap siklus hidup Kasus memakai satu warna laut. Bedanya terbaca dari isi ikon. */
    .ss-badge[data-glyph="quarter"],
    .ss-badge[data-glyph="half"],
    .ss-badge[data-glyph="three-quarter"] { --fill: var(--ss-ocean); }
    .ss-badge[data-glyph="draft"],
    .ss-badge[data-glyph="rejected"] { --fill: var(--ss-neutral); }
  }
</style>
