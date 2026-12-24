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
-->
<aside class="hidden h-full w-full bg-[#FAF9F4] p-3.5 lg:block lg:p-4">
  <div
    class="hero-frame relative h-full w-full overflow-hidden rounded-[24px] bg-[#D5E9E3] shadow-[0_20px_50px_-24px_rgba(18,59,74,0.35)] ring-1 ring-[#123B4A]/10"
  >
    <img
      {src}
      {alt}
      width="640"
      height="576"
      fetchpriority="high"
      decoding="async"
      class="hero-image h-full w-full object-cover object-center"
    />

    <!-- Gradasi halus di bawah agar kalimat singkat tetap terbaca jelas -->
    <div
      class="pointer-events-none absolute inset-x-0 bottom-0 h-36 bg-gradient-to-t from-[#123B4A]/80 via-[#123B4A]/25 to-transparent"
      aria-hidden="true"
    ></div>

    <div class="hero-caption absolute inset-x-0 bottom-0 p-7">
      <p class="font-display text-2xl font-semibold tracking-tight text-[#FAF9F4]">
        Jelajahi Nusantara dengan tenang.
      </p>
    </div>
  </div>
</aside>

<style>
  .hero-frame {
    animation: frameReveal 680ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }

  .hero-image {
    animation: imageSettle 900ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }

  .hero-caption {
    animation: captionRise 620ms cubic-bezier(0.16, 1, 0.3, 1) 180ms both;
  }

  @keyframes frameReveal {
    from {
      opacity: 0;
      transform: translateX(18px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }

  @keyframes imageSettle {
    from {
      transform: scale(1.06);
    }
    to {
      transform: scale(1);
    }
  }

  @keyframes captionRise {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .hero-frame,
    .hero-image,
    .hero-caption {
      animation: none;
    }
  }
</style>
