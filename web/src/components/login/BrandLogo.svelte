<script lang="ts">
  let {
    onNavigate,
  }: {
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
  class="inline-flex items-center gap-2.5 transition-opacity hover:opacity-85"
>
  <img
    src="/images/logo-seashift.png"
    alt=""
    width="40"
    height="40"
    decoding="async"
    class="h-9 w-9 shrink-0 object-contain lg:h-10 lg:w-10"
  />
  <span class="text-lg font-bold tracking-[-0.02em] text-[#102A3A]">Seashift</span>
</a>
