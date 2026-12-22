<!--
  MobileLoginHero.svelte
  Banner ilustrasi khusus tampilan mobile (<1024px) di bagian atas halaman Login.
-->
<div
  class="relative min-h-[210px] w-full flex-1 overflow-hidden bg-[#D5E9E3] lg:hidden"
  aria-hidden="true"
>
  <img
    src="/images/ilustrasi-nusantara.jpg"
    alt=""
    width="640"
    height="576"
    fetchpriority="high"
    decoding="async"
    class="mobile-hero-img h-full w-full scale-120 object-cover object-[50%_46%] select-none"
  />
  <div
    class="pointer-events-none absolute inset-x-0 bottom-0 h-20 bg-gradient-to-t from-[#123B4A]/35 to-transparent"
  ></div>
</div>

<style>
  .mobile-hero-img {
    animation: mobileImageSettle 750ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }

  @keyframes mobileImageSettle {
    from {
      opacity: 0.75;
      transform: scale(1.26);
    }
    to {
      opacity: 1;
      transform: scale(1.2);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .mobile-hero-img {
      animation: none;
    }
  }
</style>
