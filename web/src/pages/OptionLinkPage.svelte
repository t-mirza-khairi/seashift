<script lang="ts">
  import type { Snippet } from "svelte";
  import "../styles/dashboard.css";
  import Badge from "../components/ui/Badge.svelte";
  import Button from "../components/ui/Button.svelte";
  import { ApiError } from "../lib/api/client";
  import { fetchOptionLink, submitChoice } from "../lib/api/optionLink";
  import { demoOptionLink } from "../lib/mocks/followup";
  import { CHOICE_LABEL, canSubmitChoice, optionErrorMessage, toOptionLinkModel } from "../lib/optionLink";
  import type { Choice, OptionLinkView } from "../lib/types/followup";

  // Halaman publik untuk Peserta: tanpa login, tanpa layout dashboard.
  let {
    token,
    demoPreview = false,
    demoBar,
  }: {
    token: string;
    demoPreview?: boolean;
    demoBar?: Snippet;
  } = $props();

  let view = $state<OptionLinkView | null>(null);
  let status = $state<"loading" | "ready" | "error">("loading");
  let loadError = $state("");
  let saving = $state<Choice | null>(null);
  // Pilihan yang sedang ditandai Peserta, belum terkirim. Selalu kosong saat tautan dibuka.
  let draft = $state<Choice | null>(null);
  let notice = $state("");
  let submitError = $state("");
  // Diperbarui berkala agar tombol hilang sendiri saat tenggat lewat.
  let now = $state(new Date());

  const model = $derived(view ? toOptionLinkModel(view, now) : null);

  $effect(() => {
    const timer = setInterval(() => (now = new Date()), 30_000);
    return () => clearInterval(timer);
  });

  async function load(signal?: AbortSignal) {
    const activeToken = token;
    if (demoPreview) {
      const preview = demoOptionLink(activeToken);
      if (preview) {
        view = preview;
        now = new Date();
        status = "ready";
        return;
      }
    }
    try {
      const next = await fetchOptionLink(activeToken, signal);
      if (token !== activeToken) return;
      view = next;
      now = new Date();
      status = "ready";
    } catch (e) {
      if (token !== activeToken) return;
      if (e instanceof ApiError && e.code === "aborted") return;
      view = null;
      status = "error";
      loadError = e instanceof ApiError ? optionErrorMessage(e) : "Tautan gagal dimuat.";
    }
  }

  $effect(() => {
    void token;
    void demoPreview;
    const controller = new AbortController();
    status = "loading";
    draft = null;
    notice = "";
    submitError = "";
    load(controller.signal);
    return () => controller.abort();
  });

  async function choose(event: SubmitEvent) {
    event.preventDefault();
    const choice = draft;
    // Satu permintaan pada satu waktu; klik ganda diabaikan.
    if (saving || !view || !choice || !canSubmitChoice(choice, view.current_choice)) return;
    const activeToken = token;
    saving = choice;
    notice = "";
    submitError = "";
    try {
      if (demoPreview && demoOptionLink(activeToken)) {
        view = { ...view, current_choice: choice };
        draft = null;
        notice = `Pilihan pratinjau tersimpan: ${CHOICE_LABEL[choice]}.`;
        return;
      }
      await submitChoice(activeToken, choice);
      if (token !== activeToken) return;
      await load();
      if (token !== activeToken) return;
      draft = null;
      notice = `Pilihan tersimpan: ${CHOICE_LABEL[choice]}.`;
    } catch (e) {
      if (token !== activeToken) return;
      submitError = e instanceof ApiError ? optionErrorMessage(e) : "Pilihan gagal disimpan. Coba lagi.";
      // Setelah tenggat (410) atau refund sudah ditransfer (409), muat ulang
      // agar halaman menampilkan pilihan yang benar-benar tercatat.
      if (e instanceof ApiError && (e.status === 410 || e.status === 409)) await load();
    } finally {
      if (token === activeToken) saving = null;
    }
  }
</script>

<svelte:head>
  <title>Pilihan Trip — Seashift</title>
  <meta name="robots" content="noindex" />
</svelte:head>

<main class="ss-dashboard page">
  <div class="wrap">
    {@render demoBar?.()}

    <header class="brand">
      <img src="/images/logo-seashift.png" alt="Seashift" width="120" height="32" />
    </header>

    {#if status === "loading"}
      <p class="card" role="status">Memuat informasi Trip…</p>
    {:else if status === "error" || !model}
      <section class="card" role="alert">
        <h1>Tautan tidak dapat dibuka</h1>
        <p class="muted">{loadError}</p>
        <p class="muted">Hubungi Operator trip Anda bila Anda merasa ini keliru.</p>
      </section>
    {:else}
      <section class="card">
        <p class="muted">Halo, {model.firstName}</p>
        <h1>{model.headline}</h1>
        {#if model.detail}<p class="detail">{model.detail}</p>{/if}
        <p class="note">
          Keputusan ini diambil Operator karena kondisi cuaca atau pelayaran.
          Keputusan berlayar tetap ada pada KSOP/Syahbandar dan nakhoda.
        </p>
      </section>

      {#if model.closed}
        <section class="card final" role="status">
          <p class="muted">Tenggat Jawaban sudah lewat ({model.deadlineLabel})</p>
          <p class="final-label">{model.finalLabel}</p>
          <p class="muted">Hubungi Operator bila ada pertanyaan.</p>
        </section>
      {:else}
        <section class="card">
          <form onsubmit={choose}>
            <fieldset disabled={saving !== null}>
              <legend><h2>Pilih salah satu</h2></legend>
              <p class="muted">
                {#if model.current}
                  Pilihan tersimpan: <strong>{CHOICE_LABEL[model.current]}</strong>. Anda bisa menggantinya sampai
                {:else}
                  Anda bisa mengganti pilihan sampai
                {/if}
                <strong>{model.deadlineLabel}</strong>.
              </p>
              <div class="choices">
                {#each model.choices as choice (choice.value)}
                  <label class={["choice", { selected: draft === choice.value }]}>
                    <input class="sr-only" type="radio" name="choice" value={choice.value} bind:group={draft} />
                    <span class="choice-label">
                      {choice.label}
                      {#if model.current === choice.value}<Badge tone="success">Tersimpan</Badge>{/if}
                    </span>
                    <span class="muted">{choice.description}</span>
                  </label>
                {/each}
              </div>
              <Button class="submit" type="submit" disabled={!canSubmitChoice(draft, model.current)}>
                {saving ? "Mengirim…" : "Kirim pilihan"}
              </Button>
            </fieldset>
          </form>
          {#if notice}<p class="ok" role="status">{notice}</p>{/if}
          {#if submitError}
            <p class="err" role="alert">{submitError}</p>
            <Button class="mt-2" variant="secondary" size="sm" onclick={() => load()}>Muat ulang</Button>
          {/if}
        </section>
      {/if}

      <p class="footer muted">
        Seashift hanya mencatat pilihan Anda. Refund ditransfer langsung oleh Operator.
      </p>
    {/if}
  </div>
</main>

<style>
  .page {
    min-height: 100dvh;
    padding: 16px;
  }
  .wrap {
    display: grid;
    gap: 14px;
    max-width: 480px;
    margin: 0 auto;
  }
  .brand {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 2px;
  }
  .brand img {
    height: 32px;
    width: auto;
  }
  .card {
    padding: 18px;
    border-radius: var(--ss-radius-card);
    background: var(--ss-surface);
    box-shadow: var(--ss-shadow-card);
  }
  h1 {
    margin-top: 4px;
    font-size: 22px;
    font-weight: 700;
    line-height: 1.3;
  }
  h2 {
    font-size: 17px;
    font-weight: 700;
  }
  .muted {
    color: var(--ss-muted);
    font-size: 14px;
  }
  .detail {
    margin-top: 8px;
    font-weight: 600;
  }
  .note {
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--ss-line);
    color: var(--ss-muted);
    font-size: 13px;
  }
  .choices {
    display: grid;
    gap: 10px;
    margin-top: 14px;
  }
  .choice {
    display: grid;
    gap: 4px;
    width: 100%;
    min-height: 64px;
    padding: 14px 16px;
    border: 1.5px solid var(--ss-line);
    border-radius: 14px;
    background: var(--ss-surface);
    color: var(--ss-coastal);
    text-align: left;
    cursor: pointer;
    transition: border-color var(--ss-motion), background var(--ss-motion);
  }
  .choice:hover {
    border-color: var(--ss-aqua);
  }
  .choice:has(input:focus-visible) {
    outline: 3px solid var(--ss-ocean);
    outline-offset: 2px;
  }
  .choice.selected {
    border-color: var(--ss-ocean);
    background: var(--ss-mint);
  }
  fieldset:disabled .choice {
    cursor: wait;
  }
  fieldset {
    min-width: 0;
  }
  form :global(.submit) {
    width: 100%;
    margin-top: 14px;
  }
  .choice-label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    font-size: 16px;
    font-weight: 700;
  }
  .final-label {
    margin: 6px 0;
    font-size: 18px;
    font-weight: 700;
  }
  .ok {
    margin-top: 12px;
    color: var(--ss-success);
    font-weight: 600;
  }
  .err {
    margin-top: 12px;
    color: var(--ss-danger);
    font-weight: 600;
  }
  .footer {
    padding: 0 4px 12px;
    text-align: center;
    font-size: 12px;
  }
</style>
