<!--
  BrandLogo.svelte
  Logo resmi Seashift beserta nama aplikasi untuk halaman Login dan area akun.
-->
<script lang="ts">
  let {
    align = "center",
  }: {
    align?: "center" | "left";
  } = $props();
</script>

<div
  class="flex items-center gap-3 {align === 'left'
    ? 'justify-start'
    : 'justify-center'}"
>
  <div
    class="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-[#D5E9E3]/70 p-1.5 ring-1 ring-[#48A9A6]/25"
  >
    <img
      src="/images/logo-seashift.png"
      alt="Logo Seashift"
      width="40"
      height="40"
      decoding="async"
      class="h-full w-full object-contain"
    />
  </div>

  <div class="text-left leading-none">
    <span class="block text-xl font-extrabold tracking-tight text-[#123B4A]">
      SEA<span class="text-[#176B73]">SHIFT</span>
    </span>
  </div>
</div>
