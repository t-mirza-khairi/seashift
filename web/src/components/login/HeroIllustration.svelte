<script lang="ts">
  // Path gambar diambil dari folder web/public/images/ilustrasi-nusantara.jpg
  let {
    src = "/images/ilustrasi-nusantara.jpg",
    alt = "Ilustrasi kapal wisata bahari dan kepulauan Nusantara Seashift",
  }: { src?: string; alt?: string } = $props();
</script>

<!--
  hidden lg:block : Disembunyikan di layar kecil agar HP tetap fokus ke form login,
                    lalu muncul 50% penuh di sisi kanan pada layar desktop (>=1024px).
  h-full w-full   : Mengikuti tinggi 1 layar penuh (h-dvh) tanpa menambah tinggi halaman.
-->
<aside class="hidden lg:block relative h-full w-full overflow-hidden bg-sky-100">
  <!-- object-cover memastikan gambar memenuhi panel 50% kanan tanpa gepeng/distorsi -->
  <img
    {src}
    {alt}
    width="640"
    height="576"
    fetchpriority="high"
    decoding="async"
    class="h-full w-full object-cover object-center"
  />
</aside>
