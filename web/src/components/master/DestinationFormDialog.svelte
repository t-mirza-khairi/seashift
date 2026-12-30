<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Icon from "../icons/DashboardIcon.svelte";
  import type { SeaArea } from "../../lib/api/master";

  let {
    open,
    editing = false,
    live = false,
    saving = false,
    formError = "",
    name = $bindable(""),
    areaQuery = $bindable(""),
    seaAreaCode = $bindable(""),
    seaAreas = [],
    filteredAreas = [],
    onClose,
    onSubmit,
  }: {
    open: boolean;
    editing?: boolean;
    live?: boolean;
    saving?: boolean;
    formError?: string;
    name: string;
    areaQuery: string;
    seaAreaCode: string;
    seaAreas: SeaArea[];
    filteredAreas: SeaArea[];
    onClose: () => void;
    onSubmit: (event: SubmitEvent) => void;
  } = $props();

  let dialog = $state<HTMLDialogElement>();
  let dropdownOpen = $state(false);
  let inputText = $state("");
  let highlightedIndex = $state(0);

  const selectedArea = $derived(
    seaAreas.find((area) => area.code === seaAreaCode || area.name === seaAreaCode) ?? null,
  );

  // Daftar saran langsung dari ketikan user (prioritas awalan cocok dulu, lalu mengandung).
  const suggestions = $derived.by(() => {
    const q = areaQuery.trim().toLowerCase();
    if (!q) return seaAreas;
    const startsWith: SeaArea[] = [];
    const contains: SeaArea[] = [];
    for (const area of seaAreas) {
      const lowerName = area.name.toLowerCase();
      const lowerCode = area.code.toLowerCase();
      if (lowerName.startsWith(q)) {
        startsWith.push(area);
      } else if (lowerName.includes(q) || lowerCode.includes(q)) {
        contains.push(area);
      }
    }
    return [...startsWith, ...contains];
  });

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
      dropdownOpen = false;
      areaQuery = "";
      inputText = selectedArea?.name ?? "";
    }
    if (!open && dialog.open) {
      dialog.close();
      dropdownOpen = false;
    }
  });

  // Sinkronkan teks input saat dialog terbuka dan pilihan awal termuat dari server.
  $effect(() => {
    if (!dropdownOpen) {
      inputText = selectedArea?.name ?? "";
    }
  });

  function handleAreaInput(event: Event) {
    const value = (event.currentTarget as HTMLInputElement).value;
    inputText = value;
    areaQuery = value;
    dropdownOpen = true;
    highlightedIndex = 0;
  }

  function handleAreaFocus() {
    if (!live || saving) return;
    dropdownOpen = true;
    highlightedIndex = 0;
    // Pilih seluruh teks agar user bisa langsung mengetik 1 huruf tanpa hapus manual.
    if (selectedArea && inputText === selectedArea.name) {
      areaQuery = "";
    }
  }

  function selectArea(area: SeaArea) {
    seaAreaCode = area.code;
    inputText = area.name;
    areaQuery = "";
    dropdownOpen = false;
  }

  function clearSearch() {
    inputText = "";
    areaQuery = "";
    dropdownOpen = true;
    highlightedIndex = 0;
  }

  function handleAreaKeydown(event: KeyboardEvent) {
    if (!dropdownOpen && (event.key === "ArrowDown" || event.key === "Enter")) {
      dropdownOpen = true;
      return;
    }
    if (!dropdownOpen) return;

    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (suggestions.length > 0) {
        highlightedIndex = (highlightedIndex + 1) % suggestions.length;
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (suggestions.length > 0) {
        highlightedIndex = (highlightedIndex - 1 + suggestions.length) % suggestions.length;
      }
    } else if (event.key === "Enter") {
      if (suggestions[highlightedIndex]) {
        event.preventDefault();
        selectArea(suggestions[highlightedIndex]);
      }
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      dropdownOpen = false;
      areaQuery = "";
      inputText = selectedArea?.name ?? "";
    }
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="destination-form-dialog-title"
  closedby="any"
  onclose={onClose}
  class="destination-dialog"
>
  <div class="dialog-shell">
    <header class="dialog-header">
      <div>
        <p class="eyebrow">{editing ? "Ubah destinasi" : "Destinasi baru"}</p>
        <h2 id="destination-form-dialog-title">
          {editing ? "Ubah Data Destinasi" : "Tambah Destinasi Baru"}
        </h2>
      </div>
      <button
        type="button"
        class="close-btn"
        aria-label="Tutup form destinasi"
        onclick={() => dialog?.close()}
      >
        <Icon name="close" size={18} />
      </button>
    </header>

    <form id="mobile-destination-form" onsubmit={onSubmit} class="dialog-body" novalidate>
      <p class="hint">
        Hubungkan setiap Destinasi ke Perairan BMKG agar tinggi gelombang dan peringatan terpantau otomatis.
      </p>

      {#if !live}
        <p class="sim-banner">
          Mode simulasi aktif. Masuk ke akun Operator untuk menyimpan data Destinasi ke server.
        </p>
      {/if}

      <div class="field">
        <label for="mobile-dest-name">Nama Destinasi</label>
        <input
          id="mobile-dest-name"
          type="text"
          bind:value={name}
          placeholder="Contoh: Pulau Rubiah"
          disabled={!live || saving}
        />
      </div>

      <div class="field">
        <label for="mobile-dest-sea-area">Perairan BMKG ({seaAreas.length} pilihan)</label>
        <div class="combobox">
          <span class="combo-icon-left" aria-hidden="true">
            <Icon name="search" size={16} />
          </span>
          <input
            id="mobile-dest-sea-area"
            type="text"
            role="combobox"
            autocomplete="off"
            aria-expanded={dropdownOpen}
            aria-controls="mobile-sea-area-listbox"
            aria-autocomplete="list"
            value={inputText}
            oninput={handleAreaInput}
            onfocus={(e) => {
              handleAreaFocus();
              (e.currentTarget as HTMLInputElement).select();
            }}
            onkeydown={handleAreaKeydown}
            placeholder="Ketik nama perairan BMKG…"
            disabled={!live || saving || seaAreas.length === 0}
            class="combo-input"
          />
          {#if inputText && live && !saving}
            <button
              type="button"
              class="combo-action"
              aria-label="Hapus pencarian perairan"
              onclick={clearSearch}
            >
              <Icon name="close" size={15} />
            </button>
          {/if}
          <button
            type="button"
            class="combo-action"
            aria-label={dropdownOpen ? "Tutup daftar perairan" : "Buka daftar perairan"}
            disabled={!live || saving || seaAreas.length === 0}
            onclick={() => {
              dropdownOpen = !dropdownOpen;
              if (!dropdownOpen) {
                areaQuery = "";
                inputText = selectedArea?.name ?? "";
              }
            }}
          >
            <Icon name="chevron-down" size={16} class={dropdownOpen ? "rotate-180 transition-transform" : "transition-transform"} />
          </button>
        </div>

        {#if dropdownOpen}
          <div
            id="mobile-sea-area-listbox"
            role="listbox"
            aria-label="Pilihan Perairan BMKG"
            class="combo-list"
          >
            {#if suggestions.length === 0}
              <p class="combo-empty">
                Tidak ada perairan yang cocok dengan "{areaQuery.trim()}".
              </p>
            {:else}
              {#each suggestions as area, index (area.code)}
                <button
                  type="button"
                  role="option"
                  aria-selected={area.code === seaAreaCode}
                  class={[
                    "combo-option",
                    area.code === seaAreaCode && "is-selected",
                    index === highlightedIndex && "is-highlighted",
                  ]}
                  onmousedown={(e) => e.preventDefault()}
                  onclick={() => selectArea(area)}
                >
                  <span class="combo-option-name">{area.name}</span>
                  {#if area.code === seaAreaCode}
                    <Icon name="check" size={15} class="text-[#176b73]" />
                  {/if}
                </button>
              {/each}
            {/if}
          </div>
        {/if}

        <p class="helper">
          {#if selectedArea}
            Terpilih: <strong>{selectedArea.name}</strong>
          {:else}
            Daftar perairan diambil langsung dari data pemantauan BMKG.
          {/if}
        </p>
      </div>

      {#if formError}
        <p role="alert" class="error-box">{formError}</p>
      {/if}
    </form>

    <footer class="dialog-footer">
      <Button variant="secondary" onclick={() => dialog?.close()} disabled={saving} class="flex-1">
        Batal
      </Button>
      <Button
        type="submit"
        form="mobile-destination-form"
        loading={saving}
        disabled={!live || !seaAreaCode}
        class="flex-1"
      >
        {editing ? "Simpan Perubahan" : "Tambah Destinasi"}
      </Button>
    </footer>
  </div>
</dialog>

<style>
  .destination-dialog {
    margin: auto;
    width: min(460px, calc(100vw - 24px));
    max-height: min(88dvh, 660px);
    padding: 0;
    border: 0;
    border-radius: 22px;
    background: var(--ss-surface, #ffffff);
    color: var(--ss-coastal, #123b4a);
    box-shadow: 0 24px 64px #123b4a42;
    overflow: hidden;
  }

  .destination-dialog::backdrop {
    background: #123b4a7a;
    backdrop-filter: blur(2px);
  }

  .dialog-shell {
    display: flex;
    flex-direction: column;
    max-height: min(88dvh, 660px);
  }

  .dialog-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 18px 18px 14px;
    border-bottom: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-surface, #ffffff);
  }

  .eyebrow {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ss-ocean, #176b73);
  }

  h2 {
    margin-top: 2px;
    font-size: 18px;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: var(--ss-coastal, #123b4a);
  }

  .close-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    color: var(--ss-muted, #526977);
    background: #f2f6f7;
    cursor: pointer;
    flex: none;
  }

  .close-btn:active {
    background: var(--ss-mint, #d5e9e3);
  }

  .dialog-body {
    flex: 1;
    overflow-y: auto;
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .hint {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--ss-muted, #526977);
  }

  .sim-banner {
    border: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-warm, #faf9f4);
    border-radius: 11px;
    padding: 10px 12px;
    font-size: 12px;
    color: var(--ss-muted, #526977);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field label {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ss-coastal, #123b4a);
  }

  .field input {
    width: 100%;
    min-height: 44px;
    border-radius: 11px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: #ffffff;
    padding: 10px 12px;
    font-size: 14px;
    color: var(--ss-coastal, #123b4a);
  }

  .field input:focus {
    border-color: var(--ss-ocean, #176b73);
    outline: none;
    box-shadow: 0 0 0 4px #48a9a633;
  }

  .field input:disabled {
    background: var(--ss-warm, #faf9f4);
    opacity: 0.75;
  }

  .combobox {
    position: relative;
    display: flex;
    align-items: center;
    min-height: 44px;
    border-radius: 11px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: #ffffff;
    padding: 0 6px 0 12px;
    transition: border-color 150ms, box-shadow 150ms;
  }

  .combobox:focus-within {
    border-color: var(--ss-ocean, #176b73);
    box-shadow: 0 0 0 4px #48a9a633;
  }

  .combo-icon-left {
    display: inline-flex;
    align-items: center;
    color: var(--ss-muted, #526977);
    margin-right: 8px;
    flex: none;
  }

  .combobox input.combo-input {
    min-height: 42px;
    border: 0;
    border-radius: 0;
    background: transparent;
    padding: 8px 4px 8px 0;
    box-shadow: none;
    flex: 1;
    min-width: 0;
  }

  .combobox input.combo-input:focus {
    border: 0;
    box-shadow: none;
  }

  .combo-action {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    color: var(--ss-muted, #526977);
    cursor: pointer;
    flex: none;
  }

  .combo-action:active {
    background: #eef3f5;
  }

  .combo-list {
    max-height: 210px;
    overflow-y: auto;
    border-radius: 12px;
    border: 1px solid var(--ss-line, #dce5e8);
    background: #ffffff;
    box-shadow: 0 10px 26px -10px #123b4a33;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .combo-option {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    min-height: 40px;
    padding: 8px 10px;
    border-radius: 8px;
    text-align: left;
    font-size: 13.5px;
    color: var(--ss-coastal, #123b4a);
    cursor: pointer;
  }

  .combo-option:hover,
  .combo-option.is-highlighted {
    background: #f2f7f7;
  }

  .combo-option.is-selected {
    background: #e5f4ef;
    font-weight: 600;
    color: #124e57;
  }

  .combo-option-name {
    min-width: 0;
    flex: 1;
  }

  .combo-empty {
    padding: 14px 12px;
    text-align: center;
    font-size: 12.5px;
    color: var(--ss-muted, #526977);
  }

  .helper {
    font-size: 11.5px;
    color: var(--ss-muted, #526977);
  }

  .error-box {
    border-radius: 11px;
    border: 1px solid #fecaca;
    background: #fef2f2;
    padding: 10px 12px;
    font-size: 12px;
    font-weight: 500;
    color: #b91c1c;
  }

  .dialog-footer {
    display: flex;
    gap: 10px;
    padding: 14px 18px calc(14px + env(safe-area-inset-bottom));
    border-top: 1px solid var(--ss-line, #dce5e8);
    background: var(--ss-surface, #ffffff);
  }

  :global(body:has(dialog.destination-dialog[open])) {
    overflow: hidden;
  }
</style>
