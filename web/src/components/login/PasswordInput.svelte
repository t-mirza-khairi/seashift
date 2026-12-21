<script lang="ts">
  // $props() mengambil properti yang dikirim dari komponen induk (LoginForm).
  // $bindable('') menandakan prop `value` boleh diikat dua arah memakai `bind:value` oleh induk.
  let { value = $bindable("") }: { value: string } = $props();

  // State lokal untuk mengatur apakah password sedang ditampilkan atau disembunyikan
  let showPassword = $state(false);
</script>

<div>
  <!-- Baris label kiri & tautan "Lupa password?" di kanan -->
  <div class="flex items-center justify-between">
    <label for="password" class="block text-sm font-medium text-[#15284B]">
      Password
    </label>
    <a
      href="/lupa-password"
      class="text-xs font-medium text-[#15284B] hover:underline"
    >
      Lupa password?
    </a>
  </div>

  <!-- relative menjadi patokan posisi untuk tombol ikon mata di dalamnya (absolute) -->
  <div class="relative mt-1.5">
    <input
      id="password"
      type={showPassword ? "text" : "password"}
      bind:value
      placeholder="••••••••••••"
      autocomplete="current-password"
      class="w-full rounded-lg border border-slate-300 bg-white py-2.5 pl-3.5 pr-10 text-sm text-slate-800 placeholder:text-slate-400 focus:border-[#15284B] focus:outline-none focus:ring-2 focus:ring-[#15284B]/15"
    />

    <!--
      type="button" wajib ditulis agar mengklik ikon mata TIDAK ikut men-submit form.
      inset-y-0 right-0: menempel di sisi kanan input dengan tinggi penuh agar ikon tepat di tengah vertikal.
    -->
    <button
      type="button"
      onclick={() => (showPassword = !showPassword)}
      aria-label={showPassword ? "Sembunyikan password" : "Tampilkan password"}
      class="absolute inset-y-0 right-0 flex cursor-pointer items-center pr-3 text-slate-500 hover:text-[#15284B]"
    >
      {#if showPassword}
        <!-- Ikon Mata Dicoret (Password terlihat -> klik untuk sembunyikan) -->
        <svg
          class="h-4 w-4"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
        >
          <path stroke-linecap="round" stroke-linejoin="round" d="M3 3l18 18" />
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            d="M10.58 10.58a2 2 0 002.83 2.83"
          />
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            d="M9.88 5.09A9.77 9.77 0 0112 5c5 0 9.27 3.11 11 7a11.72 11.72 0 01-2.55 3.63M6.61 6.61A11.73 11.73 0 001 12c1.73 3.89 6 7 11 7 1.61 0 3.15-.33 4.54-.93"
          />
        </svg>
      {:else}
        <!-- Ikon Mata Terbuka (Password tersembunyi -> klik untuk tampilkan) -->
        <svg
          class="h-4 w-4"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
        >
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7S1 12 1 12z"
          />
          <circle cx="12" cy="12" r="3" />
        </svg>
      {/if}
    </button>
  </div>
</div>
