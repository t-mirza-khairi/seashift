<script lang="ts">
  import BrandLogo from "../components/login/BrandLogo.svelte";
  import HeroIllustration from "../components/login/HeroIllustration.svelte";
  import MobileLoginHero from "../components/login/MobileLoginHero.svelte";
  import RegisterForm from "../components/register/RegisterForm.svelte";

  let {
    onNavigate,
  }: {
    onNavigate?: (path: string) => void;
  } = $props();

  function handleNav(event: MouseEvent, path: string) {
    if (!onNavigate) return;
    event.preventDefault();
    onNavigate(path);
  }
</script>

<!--
  Mobile (<1024px)  : Ilustrasi Nusantara di atas + kartu form Warm White (#FAF9F4) menempel ke bawah.
  Desktop (>=1024px): Grid 2 kolom 50% kiri (form) dan 50% kanan (ilustrasi berbingkai) terkunci 1 layar penuh (h-dvh) tanpa scroll.
-->
<main
  class="flex min-h-dvh flex-col bg-[#D5E9E3] text-[#123B4A] lg:grid lg:h-dvh lg:grid-cols-2 lg:overflow-hidden lg:bg-[#FAF9F4]"
>
  <MobileLoginHero />

  <section
    class="register-sheet relative z-10 -mt-7 flex w-full shrink-0 flex-col justify-center rounded-t-[28px] bg-[#FAF9F4] px-6 pt-6 pb-[max(1.25rem,env(safe-area-inset-bottom))] shadow-[0_-10px_32px_rgba(18,59,74,0.14)] sm:px-10 lg:mt-0 lg:h-full lg:overflow-hidden lg:rounded-none lg:px-10 lg:py-4 lg:shadow-none"
  >
    <div class="mx-auto w-full max-w-[392px]">
      <div class="enter-item enter-1 flex justify-center">
        <BrandLogo align="center" {onNavigate} />
      </div>

      <header class="enter-item enter-2 mt-2 text-center">
        <h1 class="sr-only">Daftar</h1>
        <p class="text-sm text-[#4A6670]">
          Buat akun baru untuk mulai menggunakan Seashift
        </p>
      </header>

      <div class="enter-item enter-3 mt-3.5">
        <RegisterForm onSuccess={() => onNavigate?.("/masuk")} />
      </div>

      <p class="enter-item enter-4 mt-3.5 text-center text-xs text-[#4A6670]">
        Sudah punya akun?
        <a
          href="/masuk"
          onclick={(e) => handleNav(e, "/masuk")}
          class="font-semibold text-[#176B73] underline-offset-4 transition-colors hover:text-[#123B4A] hover:underline"
        >
          Masuk
        </a>
      </p>
    </div>
  </section>

  <HeroIllustration />
</main>

<style>
  .enter-item {
    animation: registerFadeUp 540ms cubic-bezier(0.16, 1, 0.3, 1) both;
  }

  .enter-1 {
    animation-delay: 40ms;
  }

  .enter-2 {
    animation-delay: 100ms;
  }

  .enter-3 {
    animation-delay: 165ms;
  }

  .enter-4 {
    animation-delay: 230ms;
  }

  @keyframes registerFadeUp {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (max-width: 1023px) {
    .register-sheet {
      animation: sheetRise 480ms cubic-bezier(0.16, 1, 0.3, 1) both;
    }

    @keyframes sheetRise {
      from {
        opacity: 0;
        transform: translateY(20px);
      }
      to {
        opacity: 1;
        transform: translateY(0);
      }
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .enter-item,
    .register-sheet {
      animation: none;
    }
  }
</style>
