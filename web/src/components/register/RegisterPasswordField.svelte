<script lang="ts">
  let {
    id,
    label,
    value = $bindable(""),
    placeholder = "••••••••",
    autocomplete = "new-password",
  }: {
    id: string;
    label: string;
    value: string;
    placeholder?: string;
    autocomplete?: "new-password" | "current-password";
  } = $props();

  let showPassword = $state(false);
</script>

<div>
  <label for={id} class="block text-xs font-semibold text-[#123B4A]">
    {label}
  </label>

  <div class="group relative mt-1">
    <span
      class="pointer-events-none absolute inset-y-0 left-0 flex items-center pl-3 text-[#48A9A6] transition-colors group-focus-within:text-[#176B73]"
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
      {id}
      type={showPassword ? "text" : "password"}
      bind:value
      {placeholder}
      {autocomplete}
      class="w-full rounded-xl border border-[#C8DDD7] bg-white py-1.5 pl-9 pr-9 text-sm text-[#123B4A] shadow-[0_1px_2px_rgba(18,59,74,0.03)] transition duration-200 placeholder:text-[#5E7A84] hover:border-[#48A9A6] focus:border-[#176B73] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
    />

    <button
      type="button"
      onclick={() => (showPassword = !showPassword)}
      aria-label={showPassword ? `Sembunyikan ${label}` : `Tampilkan ${label}`}
      class="absolute inset-y-1 right-1 flex w-7 cursor-pointer items-center justify-center rounded-lg text-[#4A6670] transition-colors hover:bg-[#D5E9E3]/70 hover:text-[#176B73]"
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
