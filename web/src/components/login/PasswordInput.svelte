<script lang="ts">
  // $props() mengambil properti yang dikirim dari komponen induk (LoginForm).
  // $bindable('') menandakan prop `value` boleh diikat dua arah memakai `bind:value` oleh induk.
  let { value = $bindable("") }: { value: string } = $props();

  // State lokal untuk mengatur apakah password sedang ditampilkan atau disembunyikan
  let showPassword = $state(false);
</script>

<div>
  <div class="flex items-center justify-between">
    <label for="password" class="block text-sm font-semibold">
      Password
    </label>
    <a
      href="/lupa-password"
      class="text-sm font-semibold underline-offset-4 hover:underline"
    >
      Lupa password?
    </a>
  </div>

  <div class="relative mt-1.5">
    <span
      class="pointer-events-none absolute inset-y-0 left-0 flex items-center pl-3.5 text-[#176B73]"
      aria-hidden="true"
    >
      <svg
        class="h-4 w-4"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <rect x="4" y="11" width="16" height="10" rx="2.5" />
        <path d="M8 11V7a4 4 0 0 1 8 0v4" />
      </svg>
    </span>

    <input
      id="password"
      type={showPassword ? "text" : "password"}
      bind:value
      placeholder="Masukkan password Anda"
      autocomplete="current-password"
      class="h-12 w-full border border-[#6F8F9B] bg-white pl-11 pr-12 text-base text-[#102A3A] transition-colors duration-200 placeholder:text-[#55707C] hover:border-[#176B73] focus:border-[#176B73] focus:outline-2 focus:-outline-offset-2 focus:outline-[#176B73]"
    />

    <button
      type="button"
      onclick={() => (showPassword = !showPassword)}
      aria-label={showPassword ? "Sembunyikan password" : "Tampilkan password"}
      class="absolute inset-y-0 right-0 flex w-12 cursor-pointer items-center justify-center text-[#34505E] transition-colors hover:text-[#176B73]"
    >
      {#if showPassword}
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
