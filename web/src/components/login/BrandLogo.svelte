<script lang="ts">
  let {
    align = "center",
    onNavigate,
  }: {
    align?: "center" | "left";
    onNavigate?: (path: string) => void;
  } = $props();

  function handleClick(event: MouseEvent) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate("/");
  }
</script>

<a
  href="/"
  onclick={handleClick}
  aria-label="Beranda Seashift"
  class="inline-flex items-center gap-3 rounded-xl transition-opacity hover:opacity-85 {align ===
  'left'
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
</a>
