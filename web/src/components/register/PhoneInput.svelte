<script lang="ts">
  let { value = $bindable("") }: { value: string } = $props();
</script>

<div>
  <label for="phone" class="block text-xs font-semibold text-[#123B4A]">
    No. Telepon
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
        <path
          d="M22 16.92v3a2 2 0 0 1-2.18 2 19.8 19.8 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.8 19.8 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72c.12.96.36 1.9.7 2.81a2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45c.91.34 1.85.58 2.81.7A2 2 0 0 1 22 16.92z"
        />
      </svg>
    </span>
    <input
      id="phone"
      type="tel"
      inputmode="numeric"
      bind:value
      placeholder="08xxxxxxxxxx"
      autocomplete="tel"
      class="w-full rounded-xl border border-[#C8DDD7] bg-white py-1.5 pl-9 pr-3 text-sm text-[#123B4A] shadow-[0_1px_2px_rgba(18,59,74,0.03)] transition duration-200 placeholder:text-[#5E7A84] hover:border-[#48A9A6] focus:border-[#176B73] focus:outline-none focus:ring-4 focus:ring-[#48A9A6]/20"
    />
  </div>
</div>
