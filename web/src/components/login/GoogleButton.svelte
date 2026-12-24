<script lang="ts">
  // Menerima fungsi callback `onclick` dari komponen induk (opsional)
  let {
    onclick,
    label = "Masuk dengan Google",
    disabled = false,
  }: { 
    onclick?: () => void; 
    label?: string ;
    disabled?: boolean;
    } = $props();
</script>

<button
  type="button"
  {onclick}
  {disabled}
  class="flex w-full cursor-pointer items-center justify-center gap-2.5 rounded-xl border border-[#C8DDD7] bg-white px-4 py-2.5 text-sm font-semibold text-[#123B4A] shadow-[0_1px_2px_rgba(18,59,74,0.04)] transition duration-200 hover:border-[#48A9A6] hover:bg-[#D5E9E3]/45 active:scale-[0.99]"
>
  <svg class="h-4 w-4 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
    <path
      fill="#4285F4"
      d="M23.49 12.27c0-.79-.07-1.55-.2-2.27H12v4.3h6.45a5.52 5.52 0 01-2.39 3.62v3h3.87c2.26-2.08 3.56-5.15 3.56-8.65z"
    />
    <path
      fill="#34A853"
      d="M12 24c3.24 0 5.96-1.07 7.95-2.91l-3.87-3c-1.08.72-2.45 1.15-4.08 1.15-3.14 0-5.8-2.12-6.75-4.97H1.25v3.09A12 12 0 0012 24z"
    />
    <path
      fill="#FBBC05"
      d="M5.25 14.27A7.2 7.2 0 014.87 12c0-.79.14-1.56.38-2.27V6.64H1.25A12 12 0 000 12c0 1.94.46 3.77 1.25 5.36l4-3.09z"
    />
    <path
      fill="#EA4335"
      d="M12 4.76c1.76 0 3.34.61 4.59 1.8l3.44-3.44C17.95 1.19 15.23 0 12 0A12 12 0 001.25 6.64l4 3.09C6.2 6.88 8.86 4.76 12 4.76z"
    />
  </svg>

  <span>{label}</span>
</button>
