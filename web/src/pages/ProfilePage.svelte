<script lang="ts">
  import { tick } from "svelte";
  import { slide } from "svelte/transition";
  import Badge from "../components/ui/Badge.svelte";
  import Button from "../components/ui/Button.svelte";
  import DashboardIcon from "../components/icons/DashboardIcon.svelte";
  import ConfirmLogoutDialog from "../components/settings/ConfirmLogoutDialog.svelte";
  import InviteAdminDialog from "../components/settings/InviteAdminDialog.svelte";
  import { ApiError } from "../lib/api/client";
  import { getMe, type AuthSession } from "../lib/api/auth";
  import {
    changeEmail,
    changePassword,
    listOperatorMembers,
    updateDisplayName,
    updateOperatorName,
    type OperatorMember,
  } from "../lib/api/profile";
  import {
    displayName,
    profileErrorMessage,
    validateDisplayName,
    validateEmailForm,
    validateOperatorName,
    validatePasswordForm,
    type EmailErrors,
    type PasswordErrors,
  } from "../lib/profile";
  import { authStore } from "../lib/stores/auth.svelte";

  let {
    session = null,
    onLogout,
    onNavigate: _onNavigate,
  }: {
    session?: AuthSession | null;
    onLogout?: () => void | Promise<void>;
    onNavigate?: (path: string) => void;
  } = $props();

  type Editor = "name" | "email" | "password" | "operator";

  const isOwner = $derived(session?.user.role === "owner");
  const isDemo = $derived(session?.operator.is_demo === true);
  const roleLabel = $derived(session?.user.role === "admin_ops" ? "Admin Ops" : "Owner");
  const hasPassword = $derived(session?.user.has_password !== false);
  const shownName = $derived(displayName(session));
  const initials = $derived(toInitials(shownName));

  function toInitials(text: string) {
    const words = text.replace(/@.*/, "").split(/[\s._-]+/).filter(Boolean);
    const letters = words.length > 1 ? words[0][0] + words[1][0] : text.slice(0, 2);
    return letters.toUpperCase();
  }

  // Satu editor terbuka dalam satu waktu; tombol pemicunya menerima fokus lagi saat ditutup.
  let editing = $state<Editor | null>(null);
  let saving = $state(false);
  let formError = $state<string | null>(null);
  let notice = $state<{ key: Editor; text: string } | null>(null);

  let nameInput = $state("");
  let operatorInput = $state("");
  let emailForm = $state({ email: "", password: "" });
  let emailErrors = $state<EmailErrors>({});
  let passwordForm = $state({ current: "", next: "", confirm: "" });
  let passwordErrors = $state<PasswordErrors>({});

  const reduceMotion =
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const reveal = { duration: reduceMotion ? 0 : 180 };

  async function open(key: Editor) {
    editing = key;
    formError = null;
    notice = null;
    nameInput = session?.user.display_name ?? "";
    operatorInput = session?.operator.name ?? "";
    emailForm = { email: "", password: "" };
    emailErrors = {};
    passwordForm = { current: "", next: "", confirm: "" };
    passwordErrors = {};
    await tick();
    document.querySelector<HTMLInputElement>(`#editor-${key} input`)?.focus();
  }

  async function close(key: Editor, message?: string) {
    editing = null;
    formError = null;
    if (message) notice = { key, text: message };
    await tick();
    document.getElementById(`edit-${key}`)?.focus();
  }

  /** Ambil ulang /api/me supaya topbar dan sidebar langsung memakai data baru. */
  async function refreshSession() {
    try {
      const me = await getMe();
      if (me) authStore.session = me;
    } catch {
      // Data sudah tersimpan di server; tampil setelah halaman dimuat ulang.
    }
  }

  async function submit(key: Editor, run: () => Promise<unknown>, message: string) {
    saving = true;
    formError = null;
    try {
      await run();
      await refreshSession();
      await close(key, message);
    } catch (error) {
      const text = profileErrorMessage(error);
      const wrongPassword = error instanceof ApiError && error.code === "wrong_password";
      if (wrongPassword && key === "password") passwordErrors = { current: text };
      else if (wrongPassword && key === "email") emailErrors = { password: text };
      else if (error instanceof ApiError && error.code === "email_taken") emailErrors = { email: text };
      else formError = text;
    } finally {
      saving = false;
    }
  }

  function saveName(event: SubmitEvent) {
    event.preventDefault();
    formError = validateDisplayName(nameInput);
    if (formError) return;
    void submit("name", () => updateDisplayName(nameInput.trim() || null), "Nama tampilan disimpan.");
  }

  function saveEmail(event: SubmitEvent) {
    event.preventDefault();
    emailErrors = validateEmailForm(emailForm, session?.user.email ?? "");
    if (Object.keys(emailErrors).length > 0) return;
    void submit("email", () => changeEmail(emailForm.email, emailForm.password), "Email diganti. Gunakan email baru saat masuk berikutnya.");
  }

  function savePassword(event: SubmitEvent) {
    event.preventDefault();
    passwordErrors = validatePasswordForm(passwordForm);
    if (Object.keys(passwordErrors).length > 0) return;
    void submit("password", () => changePassword(passwordForm.current, passwordForm.next), "Kata sandi diganti.");
  }

  function saveOperator(event: SubmitEvent) {
    event.preventDefault();
    formError = validateOperatorName(operatorInput);
    if (formError) return;
    void submit("operator", () => updateOperatorName(operatorInput.trim()), "Nama Operator disimpan.");
  }

  let members = $state<OperatorMember[] | null>(null);
  let membersError = $state<string | null>(null);
  let inviteOpen = $state(false);
  let logoutOpen = $state(false);
  let loggingOut = $state(false);

  async function confirmLogout() {
    if (!onLogout || loggingOut) return;
    loggingOut = true;
    try {
      await onLogout();
    } finally {
      loggingOut = false;
      logoutOpen = false;
    }
  }

  $effect(() => {
    if (!session || !isOwner) return;
    const controller = new AbortController();
    members = null;
    membersError = null;
    listOperatorMembers(controller.signal)
      .then((rows) => {
        members = rows;
      })
      .catch((error) => {
        if (error instanceof ApiError && error.code === "aborted") return;
        membersError = profileErrorMessage(error);
      });
    return () => controller.abort();
  });

  const memberName = (m: OperatorMember) => m.display_name?.trim() || m.email;
  const memberRole = (role: OperatorMember["role"]) => (role === "owner" ? "Owner" : "Admin Ops");
</script>

<!-- Selama form terbuka, tombolnya disembunyikan; Batal di form mengembalikan fokus ke sini. -->
{#snippet editButton(key: Editor, label: string)}
  {#if editing !== key}
    <Button
      id="edit-{key}"
      variant="secondary"
      size="sm"
      disabled={isDemo || editing !== null}
      aria-expanded="false"
      onclick={() => open(key)}
    >
      {label}
    </Button>
  {/if}
{/snippet}

{#snippet actions(key: Editor, submitLabel: string)}
  <div class="actions">
    <Button type="submit" size="sm" loading={saving}>{submitLabel}</Button>
    <Button variant="ghost" size="sm" disabled={saving} onclick={() => close(key)}>Batal</Button>
    {#if formError}<p role="alert" class="error">{formError}</p>{/if}
  </div>
{/snippet}

{#snippet saved(key: Editor)}
  {#if notice?.key === key}<p role="status" class="saved">{notice.text}</p>{/if}
{/snippet}

{#if !session}
  <section class="identity">
    <p>Masuk ke akun Operator untuk melihat dan mengubah profil Anda.</p>
    <a class="link" href="/masuk">Masuk sekarang</a>
  </section>
{:else}
  <div class={["profile", { "with-team": isOwner }]}>
    {#if isDemo}
      <p role="note" class="demo">Ini Operator demo. Profil hanya bisa dilihat, karena data demo diatur ulang setiap malam.</p>
    {/if}

    <section class="identity" aria-label="Ringkasan akun">
      <!-- Panorama bahari khusus tampilan ponsel: ombak natural, pulau, rute trip, dan kapal. -->
      <div class="coastal-banner" aria-hidden="true">
        <svg
          class="coastal-scene"
          viewBox="0 0 360 112"
          fill="none"
          preserveAspectRatio="xMidYMax slice"
          focusable="false"
        >
          <!-- Langit pagi cerah -->
          <rect width="360" height="112" fill="#EAF4F2" />
          <!-- Matahari hangat natural -->
          <circle cx="308" cy="28" r="14" fill="#F8EED3" />
          <circle cx="308" cy="28" r="9" fill="#F2DFAC" />
          <!-- Pulau jauh kiri -->
          <path d="M-8 76 C18 54, 52 50, 86 66 C102 73, 118 76, 134 76 Z" fill="#C9E2DC" />
          <path d="M12 76 C32 62, 54 60, 78 72 L92 76 Z" fill="#B5D6CE" />
          <!-- Pulau jauh kanan -->
          <path d="M222 76 C246 58, 272 48, 304 54 C326 58, 344 68, 368 76 Z" fill="#C3DFD8" />
          <path d="M258 76 C278 60, 300 56, 326 66 L346 76 Z" fill="#AED2C9" />
          <!-- Garis rute trip antar pulau -->
          <path
            d="M74 68 Q162 34 256 64"
            stroke="#176B73"
            stroke-opacity="0.48"
            stroke-width="1.6"
            stroke-dasharray="4 4"
            stroke-linecap="round"
          />
          <circle cx="74" cy="68" r="3" fill="#176B73" />
          <circle cx="256" cy="64" r="3" fill="#176B73" />
          <!-- Siluet kapal trip antar pulau -->
          <g transform="translate(178 44)">
            <path d="M4 17 L2 11 H34 L30 17 Z" fill="#123B4A" />
            <path d="M9 11 V6.5 H24 L26.5 11 Z" fill="#FFFFFF" stroke="#123B4A" stroke-width="1.4" stroke-linejoin="round" />
            <rect x="12" y="8" width="4" height="2" rx="0.5" fill="#48A9A6" />
            <rect x="18" y="8" width="4" height="2" rx="0.5" fill="#48A9A6" />
            <path d="M16 6.5 V3.5" stroke="#123B4A" stroke-width="1.4" stroke-linecap="round" />
            <path d="M16 3.8 L21.5 5.2 L16 6.4 Z" fill="#D99A26" />
            <path d="M-6 18.5 Q0 17 5 18.5" stroke="#176B73" stroke-opacity="0.45" stroke-width="1.2" stroke-linecap="round" />
          </g>
          <!-- Lapisan ombak belakang -->
          <path
            d="M0 78 Q45 69 90 77 T180 76 T270 77 T360 74 L360 112 L0 112 Z"
            fill="#D5E9E3"
          />
          <!-- Garis riak ombak tipis -->
          <path
            d="M24 85 Q42 82 60 85 M146 84 Q168 80 190 84 M262 86 Q282 82 302 86"
            stroke="#48A9A6"
            stroke-opacity="0.45"
            stroke-width="1.4"
            stroke-linecap="round"
          />
          <!-- Lapisan ombak depan menyatu dengan kartu putih -->
          <path
            d="M0 95 Q52 86 108 94 T224 93 T360 90 L360 112 L0 112 Z"
            fill="#FFFFFF"
          />
        </svg>
        <span class="banner-role">
          <DashboardIcon name="compass" size={14} />
          {roleLabel}
        </span>
      </div>

      <div class="identity-content">
        <div class="identity-top">
          <span class="avatar" aria-hidden="true">{initials}</span>
          <div class="min-w-0 identity-meta">
            <p class="name">{shownName}</p>
            <p class="sub">{session.user.email}</p>
            <p class="sub desktop-role">{roleLabel} di <strong>{session.operator.name}</strong></p>
          </div>
        </div>

        <div class="mobile-operator-bar" aria-label="Operator aktif">
          <span class="operator-icon" aria-hidden="true">
            <DashboardIcon name="ship" size={18} />
          </span>
          <div class="min-w-0">
            <span class="operator-caption">Operator Trip Bahari</span>
            <strong class="operator-title">{session.operator.name}</strong>
          </div>
        </div>

        {#if onLogout}
          <Button class="logout" variant="ghost" onclick={() => (logoutOpen = true)}>
            <svg class="logout-icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
              <polyline points="16 17 21 12 16 7" />
              <line x1="21" y1="12" x2="9" y2="12" />
            </svg>
            Keluar
          </Button>
        {/if}
      </div>
    </section>

    <!-- Kolom kiri: pengaturan milik pengguna dan Operator. -->
    <div class="settings">
    <section class="group" aria-labelledby="group-account">
      <h2 id="group-account">
        <span class="section-icon" aria-hidden="true">
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="8" r="4" />
            <path d="M4 20a8 8 0 0 1 16 0" />
          </svg>
        </span>
        Akun
      </h2>
      <div class="panel">
        <div class="row">
          <div class="field">
            <span class="label">Nama tampilan</span>
            <span class={["value", !session.user.display_name?.trim() && "muted"]}>
              {session.user.display_name?.trim() || "Belum diisi. Topbar memakai email."}
            </span>
            {@render saved("name")}
          </div>
          {@render editButton("name", "Ubah")}
          {#if editing === "name"}
            <form id="editor-name" class="editor" transition:slide={reveal} onsubmit={saveName} novalidate>
              <label for="profile-name" class="label">Nama tampilan</label>
              <input id="profile-name" class="input" autocomplete="name" maxlength="120" bind:value={nameInput}
                aria-describedby="profile-name-help" />
              <p id="profile-name-help" class="help">Kosongkan untuk memakai email.</p>
              {@render actions("name", "Simpan nama")}
            </form>
          {/if}
        </div>

        <div class="row">
          <div class="field">
            <span class="label">Email</span>
            <span class="value">{session.user.email}</span>
            {#if !hasPassword}
              <span class="help">Atur kata sandi lebih dulu untuk mengganti email akun Google.</span>
            {/if}
            {@render saved("email")}
          </div>
          {#if hasPassword}{@render editButton("email", "Ganti email")}{/if}
          {#if editing === "email"}
            <form id="editor-email" class="editor" transition:slide={reveal} onsubmit={saveEmail} novalidate>
              <div class="grid gap-1">
                <label for="email-new" class="label">Email baru</label>
                <input id="email-new" class="input" type="email" autocomplete="email" bind:value={emailForm.email}
                  aria-invalid={emailErrors.email ? "true" : undefined}
                  aria-describedby={emailErrors.email ? "email-new-error" : undefined} />
                {#if emailErrors.email}<p id="email-new-error" class="error">{emailErrors.email}</p>{/if}
              </div>
              <div class="grid gap-1">
                <label for="email-password" class="label">Kata sandi saat ini</label>
                <input id="email-password" class="input" type="password" autocomplete="current-password"
                  bind:value={emailForm.password} aria-invalid={emailErrors.password ? "true" : undefined}
                  aria-describedby={emailErrors.password ? "email-password-error" : undefined} />
                {#if emailErrors.password}<p id="email-password-error" class="error">{emailErrors.password}</p>{/if}
              </div>
              <p class="help">Email baru langsung dipakai untuk masuk berikutnya.</p>
              {@render actions("email", "Ganti email")}
            </form>
          {/if}
        </div>

        <div class="row">
          <div class="field">
            <span class="label">Kata sandi</span>
            {#if hasPassword}
              <span class="value dots" aria-label="Kata sandi tersimpan">••••••••</span>
            {:else}
              <span class="value muted">Belum diatur. Akun ini masuk lewat Google.</span>
            {/if}
            {@render saved("password")}
          </div>
          {#if hasPassword}{@render editButton("password", "Ubah kata sandi")}{/if}
          {#if editing === "password"}
            <form id="editor-password" class="editor" transition:slide={reveal} onsubmit={savePassword} novalidate>
              {#each [
                { key: "current", label: "Kata sandi saat ini", auto: "current-password" },
                { key: "next", label: "Kata sandi baru", auto: "new-password" },
                { key: "confirm", label: "Ulangi kata sandi baru", auto: "new-password" },
              ] as const as field (field.key)}
                <div class="grid gap-1">
                  <label for="password-{field.key}" class="label">{field.label}</label>
                  <input id="password-{field.key}" class="input" type="password" autocomplete={field.auto}
                    bind:value={passwordForm[field.key]}
                    aria-invalid={passwordErrors[field.key] ? "true" : undefined}
                    aria-describedby={passwordErrors[field.key] ? `password-${field.key}-error` : undefined} />
                  {#if passwordErrors[field.key]}
                    <p id="password-{field.key}-error" class="error">{passwordErrors[field.key]}</p>
                  {/if}
                </div>
              {/each}
              <p class="help">Minimal 8 karakter dan berbeda dari kata sandi sekarang.</p>
              {@render actions("password", "Ganti kata sandi")}
            </form>
          {/if}
        </div>
      </div>
    </section>

    <section class="group" aria-labelledby="group-operator">
      <h2 id="group-operator">
        <span class="section-icon" aria-hidden="true">
          <DashboardIcon name="ship" size={15} />
        </span>
        Operator
      </h2>
      <div class="panel">
        <div class="row">
          <div class="field">
            <span class="label">Nama Operator</span>
            <span class="value">{session.operator.name}</span>
            {#if !isOwner}<span class="help">Hanya Owner yang bisa mengubah nama Operator.</span>{/if}
            {@render saved("operator")}
          </div>
          {#if isOwner}{@render editButton("operator", "Ubah")}{/if}
          {#if editing === "operator"}
            <form id="editor-operator" class="editor" transition:slide={reveal} onsubmit={saveOperator} novalidate>
              <label for="profile-operator" class="label">Nama Operator</label>
              <input id="profile-operator" class="input" autocomplete="organization" maxlength="120"
                bind:value={operatorInput} aria-describedby="profile-operator-help" />
              <p id="profile-operator-help" class="help">Tampil di sidebar dan di pesan untuk Peserta.</p>
              {@render actions("operator", "Simpan nama Operator")}
            </form>
          {/if}
        </div>
      </div>
    </section>
    </div>

    {#if isOwner}
      <section class="group team" aria-labelledby="group-team">
        <div class="group-head">
          <h2 id="group-team">
            <span class="section-icon" aria-hidden="true">
              <DashboardIcon name="users" size={15} />
            </span>
            Anggota tim
          </h2>
          <button
            type="button"
            class="link invite-trigger"
            onclick={() => (inviteOpen = true)}
          >
            Undang Admin Ops
          </button>
        </div>
        <div class="panel">
          {#if membersError}
            <div class="row"><p role="alert" class="value muted">{membersError}</p></div>
          {:else if members === null}
            <div class="row"><p role="status" class="value muted">Memuat anggota tim…</p></div>
          {:else}
            <ul>
              {#each members as member (member.id)}
                <li class="row">
                  <span class="member">
                    <span class="avatar small" aria-hidden="true">{toInitials(memberName(member))}</span>
                    <span class="min-w-0">
                      <span class="value block truncate">{memberName(member)}</span>
                      {#if member.display_name?.trim()}<span class="help block truncate">{member.email}</span>{/if}
                    </span>
                  </span>
                  <Badge tone="neutral" glyph="dot">{memberRole(member.role)}</Badge>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      </section>
      <InviteAdminDialog
        open={inviteOpen}
        operatorName={session.operator.name}
        disabled={isDemo}
        onClose={() => (inviteOpen = false)}
      />
    {/if}

    {#if onLogout}
      <ConfirmLogoutDialog
        open={logoutOpen}
        accountName={shownName}
        accountEmail={session.user.email}
        loading={loggingOut}
        onClose={() => (logoutOpen = false)}
        onConfirm={confirmLogout}
      />
    {/if}

    <div class="mobile-wave-end" aria-hidden="true">
      <svg width="140" height="14" viewBox="0 0 140 14" fill="none" focusable="false">
        <path
          d="M2 8 Q14 2 26 8 T50 8 T74 8 T98 8 T122 8 T138 8"
          stroke="#B5D3CE"
          stroke-width="1.6"
          stroke-linecap="round"
        />
      </svg>
    </div>
  </div>
{/if}

<style>
  .profile {
    display: grid;
    gap: 2rem;
    max-width: 44rem;
  }
  .settings {
    display: grid;
    gap: 2rem;
    min-width: 0;
  }
  /* Layar lebar: Anggota tim (khusus Owner) mengisi kolom kanan. */
  @media (min-width: 1280px) {
    .profile.with-team {
      max-width: 78rem;
      grid-template-columns: minmax(0, 44rem) minmax(18rem, 1fr);
      column-gap: 3rem;
      align-items: start;
    }
    .with-team > :not(.settings, .team) {
      grid-column: 1 / -1;
    }
  }

  /* Kepala identitas: satu-satunya bagian yang menonjol di halaman ini. */
  .identity {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1.25rem;
    padding-bottom: 2rem;
    border-bottom: 1px solid var(--ss-line);
  }
  .avatar {
    display: grid;
    place-items: center;
    flex: none;
    width: 4rem;
    height: 4rem;
    border-radius: 50%;
    background: var(--ss-coastal);
    color: var(--ss-mint);
    font-size: 1.375rem;
    font-weight: 700;
  }
  .avatar.small {
    width: 2.25rem;
    height: 2.25rem;
    font-size: 0.8125rem;
  }
  .name {
    font-size: 1.375rem;
    font-weight: 700;
    line-height: 1.25;
    color: var(--ss-coastal);
    overflow-wrap: anywhere;
  }
  .sub {
    margin-top: 0.125rem;
    font-size: 0.875rem;
    color: var(--ss-muted);
    overflow-wrap: anywhere;
  }
  .sub strong {
    font-weight: 600;
    color: var(--ss-coastal);
  }
  .identity :global(.logout) {
    margin-left: auto;
  }

  /* Grup: judul di atas daftar baris pengaturan. */
  .group {
    display: grid;
    gap: 0.75rem;
  }
  .group h2 {
    font-size: 1rem;
    font-weight: 700;
    color: var(--ss-coastal);
  }
  .group-head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem 1rem;
  }
  .panel {
    border: 1px solid var(--ss-line);
    border-radius: 14px;
    background: var(--ss-surface);
  }
  .panel > .row + .row,
  .panel li + li {
    border-top: 1px solid var(--ss-line);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem 1rem;
    min-height: 3.5rem;
    padding: 1rem 1.25rem;
  }
  .field {
    display: grid;
    gap: 0.125rem;
    min-width: 0;
    flex: 1 1 16rem;
  }
  .label {
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--ss-muted);
  }
  .value {
    font-size: 0.9375rem;
    font-weight: 500;
    color: var(--ss-coastal);
    overflow-wrap: anywhere;
  }
  .value.muted {
    font-weight: 400;
    color: var(--ss-muted);
  }
  .dots {
    letter-spacing: 0.15em;
  }
  .member {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-width: 0;
  }

  .editor {
    display: grid;
    gap: 0.875rem;
    flex-basis: 100%;
    max-width: 30rem;
    padding-top: 0.25rem;
  }
  .editor > .label {
    margin-bottom: -0.5rem;
    color: var(--ss-coastal);
  }
  .editor .grid .label {
    color: var(--ss-coastal);
  }
  .input {
    min-height: 44px;
    padding: 0 12px;
    border: 1px solid var(--ss-line);
    border-radius: var(--ss-radius-control);
    background: var(--ss-surface);
    font-size: 0.875rem;
    color: var(--ss-coastal);
  }
  .input:focus {
    border-color: var(--ss-ocean);
    outline: none;
    box-shadow: 0 0 0 4px #48a9a633;
  }
  .input[aria-invalid="true"] {
    border-color: var(--ss-danger);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }

  .help {
    font-size: 0.75rem;
    line-height: 1.5;
    color: var(--ss-muted);
  }
  .error {
    font-size: 0.8125rem;
    font-weight: 500;
    color: #a83a3a;
  }
  .saved {
    margin-top: 0.25rem;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--ss-success);
  }
  .link {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    font-weight: 600;
    color: var(--ss-ocean);
  }
  .group-head .link {
    min-height: 0;
    font-size: 0.875rem;
  }
  .invite-trigger {
    border: 0;
    padding: 0;
    background: transparent;
    cursor: pointer;
  }
  .invite-trigger:hover {
    text-decoration: underline;
  }
  /* Elemen khusus ponsel disembunyikan penuh pada layar desktop/tablet. */
  .coastal-banner,
  .mobile-operator-bar,
  .section-icon,
  .logout-icon,
  .mobile-wave-end {
    display: none;
  }
  .identity-content,
  .identity-top {
    display: contents;
  }

  .demo {
    padding: 12px 16px;
    border: 1px solid #e9d3a6;
    border-radius: 12px;
    background: #fdf6e7;
    font-size: 0.875rem;
    color: #6b4a0c;
  }

  /* Tampilan khusus ponsel: terang untuk lapangan, bernuansa ombak, kapal, dan trip antar pulau. */
  @media (max-width: 760px) {
    .profile {
      gap: 1.375rem;
    }
    .settings {
      gap: 1.375rem;
    }

    /* Kartu identitas bahari */
    .identity {
      display: block;
      padding: 0;
      border: 1px solid #cfe0de;
      border-radius: 20px;
      background: var(--ss-surface);
      box-shadow: 0 2px 10px #123b4a0d;
      overflow: hidden;
    }
    .coastal-banner {
      position: relative;
      display: block;
      height: 112px;
      background: #eaf4f2;
      overflow: hidden;
    }
    .coastal-scene {
      display: block;
      width: 100%;
      height: 100%;
    }
    .banner-role {
      position: absolute;
      top: 12px;
      left: 12px;
      display: inline-flex;
      align-items: center;
      gap: 6px;
      padding: 5px 11px;
      border: 1px solid #c5dbd7;
      border-radius: 999px;
      background: #ffffff;
      color: var(--ss-coastal);
      font-size: 0.75rem;
      font-weight: 700;
      letter-spacing: 0.01em;
    }

    .identity-content {
      display: grid;
      gap: 0.875rem;
      padding: 0 1.125rem 1.125rem;
    }
    .identity-top {
      display: flex;
      align-items: flex-end;
      gap: 0.875rem;
      margin-top: -28px;
      position: relative;
      z-index: 1;
    }
    .identity-top .avatar {
      width: 4.25rem;
      height: 4.25rem;
      border: 4px solid var(--ss-surface);
      box-shadow: 0 2px 6px #123b4a1f;
      font-size: 1.375rem;
    }
    .identity-meta {
      padding-top: 26px;
      padding-bottom: 2px;
    }
    .name {
      font-size: 1.25rem;
      line-height: 1.2;
      letter-spacing: -0.015em;
    }
    .sub {
      margin-top: 0.25rem;
      font-size: 0.875rem;
      color: #435e6b;
    }
    .desktop-role {
      display: none;
    }

    .mobile-operator-bar {
      display: flex;
      align-items: center;
      gap: 0.75rem;
      padding: 0.75rem 0.875rem;
      border: 1px solid #e6dfd0;
      border-radius: 13px;
      background: #f8f5ec;
    }
    .operator-icon {
      display: grid;
      place-items: center;
      flex: none;
      width: 2.25rem;
      height: 2.25rem;
      border-radius: 10px;
      background: #e3f1ed;
      color: var(--ss-ocean);
    }
    .operator-caption {
      display: block;
      font-size: 0.75rem;
      font-weight: 600;
      color: #4d6673;
    }
    .operator-title {
      display: block;
      font-size: 0.9375rem;
      font-weight: 700;
      color: var(--ss-coastal);
      overflow-wrap: anywhere;
    }

    .logout-icon {
      display: inline-block;
      flex: none;
    }
    .identity :global(.logout) {
      margin-left: 0;
      width: 100%;
      min-height: 44px;
      border: 1px solid #d5e2e0;
      border-radius: 12px;
      background: #faf9f4;
      color: var(--ss-coastal);
      font-size: 0.875rem;
      font-weight: 600;
    }
    .identity :global(.logout:enabled:hover),
    .identity :global(.logout:enabled:active) {
      background: #eef5f3;
    }

    /* Judul grup dengan ikon garis bersih */
    .group {
      gap: 0.625rem;
    }
    .group h2 {
      display: flex;
      align-items: center;
      gap: 0.5rem;
      font-size: 1rem;
      letter-spacing: -0.01em;
    }
    .section-icon {
      display: grid;
      place-items: center;
      flex: none;
      width: 1.75rem;
      height: 1.75rem;
      border-radius: 9px;
      background: #e3f1ed;
      color: var(--ss-ocean);
    }

    /* Panel pengaturan terang dan mudah dibaca di bawah sinar matahari */
    .panel {
      border: 1px solid #d2e2df;
      border-radius: 18px;
      box-shadow: 0 2px 8px #123b4a0a;
      overflow: hidden;
    }
    .panel > .row + .row,
    .panel li + li {
      border-top-color: #e4eeec;
    }
    .row {
      padding: 1rem;
      gap: 0.875rem;
    }
    .field {
      gap: 0.25rem;
      flex: 1 1 11rem;
    }
    .label {
      font-size: 0.8125rem;
      color: #46616e;
    }
    .value {
      font-size: 1rem;
      font-weight: 600;
      line-height: 1.35;
    }
    .value.muted {
      font-size: 0.9375rem;
      color: #4d6673;
    }
    .help {
      font-size: 0.8125rem;
      color: #46616e;
    }

    /* Tombol ubah yang nyaman disentuh untuk semua kalangan */
    .row > :global(.ss-button) {
      min-height: 44px;
      padding: 0.5rem 0.9375rem;
      border-color: #c7dcd8;
      border-radius: 11px;
      background: #f2f8f6;
      color: var(--ss-coastal);
      font-size: 0.875rem;
      font-weight: 600;
    }
    .row > :global(.ss-button:enabled:hover),
    .row > :global(.ss-button:enabled:active) {
      background: #e1f0ec;
    }

    /* Form edit inline: bidang kontras tinggi agar fokus di lapangan */
    .editor {
      max-width: none;
      padding: 0.875rem;
      border: 1px solid #dce8e6;
      border-radius: 13px;
      background: #faf9f4;
      gap: 0.875rem;
    }
    .input {
      min-height: 48px;
      padding: 0 14px;
      border-color: #c3d6d4;
      border-radius: 11px;
      font-size: 1rem;
    }
    .actions {
      display: grid;
      grid-template-columns: 1fr auto;
      gap: 0.5rem;
    }
    .actions :global(.ss-button) {
      min-height: 46px;
      font-size: 0.875rem;
      border-radius: 11px;
    }
    .actions .error {
      grid-column: 1 / -1;
    }

    /* Bagian Anggota tim */
    .group-head {
      align-items: center;
    }
    .group-head .link {
      min-height: 40px;
      padding: 0 0.75rem;
      border: 1px solid #c7dcd8;
      border-radius: 10px;
      background: #eaf4f2;
      color: var(--ss-coastal);
      font-size: 0.8125rem;
      font-weight: 600;
    }
    .member .avatar.small {
      width: 2.5rem;
      height: 2.5rem;
      background: #e3f1ed;
      color: var(--ss-coastal);
      font-size: 0.875rem;
    }

    /* Penutup ombak ringan di akhir halaman */
    .mobile-wave-end {
      display: flex;
      justify-content: center;
      padding-top: 0.25rem;
    }
  }
</style>
