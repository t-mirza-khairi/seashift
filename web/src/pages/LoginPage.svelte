<script lang="ts">
  import BrandLogo from "../components/login/BrandLogo.svelte";
  import LoginForm from "../components/login/LoginForm.svelte";
  import HeroIllustration from "../components/login/HeroIllustration.svelte";
  import MobileLoginHero from "../components/login/MobileLoginHero.svelte";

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
  Desktop (>=1024px): Grid 2 kolom 50% kiri (form) dan 50% kanan (ilustrasi berbingkai) terkunci 1 layar (h-dvh).
-->
<main
  class="flex min-h-dvh flex-col bg-[#D5E9E3] text-[#123B4A] lg:grid lg:h-dvh lg:grid-cols-2 lg:overflow-hidden lg:bg-[#FAF9F4]"
>
  <MobileLoginHero />

  <section
    class="login-sheet relative z-10 -mt-7 flex w-full shrink-0 flex-col justify-center rounded-t-[28px] bg-[#FAF9F4] px-6 pt-7 pb-[max(1.5rem,env(safe-area-inset-bottom))] shadow-[0_-10px_32px_rgba(18,59,74,0.14)] sm:px-10 lg:mt-0 lg:h-full lg:rounded-none lg:px-12 lg:py-8 lg:shadow-none"
  >
    <div class="mx-auto w-full max-w-[392px]">
      <div class="enter-item enter-1 flex justify-center">
        <BrandLogo align="center" {onNavigate} />
      </div>

      <header class="enter-item enter-2 mt-5 text-center lg:mt-6">
        <h1
          class="font-display text-3xl font-bold tracking-tight text-[#123B4A] lg:text-[2.15rem] lg:leading-tight"
        >
          Masuk
        </h1>
        <p class="mt-1.5 text-sm text-[#4A6670]">
          Silakan masuk ke akun Anda
        </p>
      </header>

      <div class="enter-item enter-3 mt-6">
        <LoginForm onSuccess={() => onNavigate?.("/dashboard")} />
      </div>

      <p class="enter-item enter-4 mt-6 text-center text-xs text-[#4A6670]">
        Belum punya akun?
        <a
          href="/daftar"
          onclick={(e) => handleNav(e, "/daftar")}
          class="font-semibold text-[#176B73] underline-offset-4 transition-colors hover:text-[#123B4A] hover:underline"
        >
          Daftar
        </a>
      </p>
    </div>
  </section>

  <HeroIllustration />
</main>

<style>
  .enter-item {
    animation: loginFadeUp 540ms cubic-bezier(0.16, 1, 0.3, 1) both;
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

  @keyframes loginFadeUp {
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
    .login-sheet {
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
    .login-sheet {
      animation: none;
    }
  }
</style>
