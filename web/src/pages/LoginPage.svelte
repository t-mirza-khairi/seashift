<script lang="ts">
  import BrandLogo from "../components/login/BrandLogo.svelte";
  import LoginForm from "../components/login/LoginForm.svelte";
  import HeroIllustration from "../components/login/HeroIllustration.svelte";
</script>

<!--
  h-dvh overflow-hidden : Mengunci tinggi halaman tepat 1 layar penuh (dynamic viewport height)
                          tanpa scrollbar vertikal.
  grid-cols-1           : Di layar HP/tablet kecil, tampil 1 kolom (form penuh).
  lg:grid-cols-2        : Di layar desktop (>=1024px), dibagi persis 50% kiri dan 50% kanan.
-->
<main class="h-dvh overflow-hidden grid grid-cols-1 lg:grid-cols-2 bg-white">
  <!-- Panel Kiri (50%): Area Form Login -->
  <section class="flex h-full items-center justify-center px-6 py-6 sm:px-10">
    <!-- max-w-sm membatasi lebar form agar tetap proporsional dan rapi di tengah -->
    <div class="w-full max-w-sm">
      <BrandLogo />

      <!-- Judul & Subjudul -->
      <header class="mt-5 text-center">
        <h1 class="text-3xl font-bold tracking-tight text-[#15284B]">
          Masuk
        </h1>
        <p class="mt-1.5 text-sm text-slate-500">
          Silakan masuk ke akun Anda
        </p>
      </header>

      <!-- Form Utama -->
      <div class="mt-6">
        <LoginForm />
      </div>

      <!-- Footer Link Daftar -->
      <p class="mt-5 text-center text-xs text-slate-500">
        Belum punya akun?
        <a
          href="/daftar"
          class="font-semibold text-[#15284B] hover:underline"
        >
          Daftar
        </a>
      </p>
    </div>
  </section>

  <!-- Panel Kanan (50%): Ilustrasi Wisata Bahari -->
  <HeroIllustration />
</main>
