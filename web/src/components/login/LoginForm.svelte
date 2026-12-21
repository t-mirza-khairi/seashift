<script lang="ts">
  import PasswordInput from "./PasswordInput.svelte";
  import GoogleButton from "./GoogleButton.svelte";

  // $state() adalah fitur Svelte 5 untuk membuat variabel reaktif.
  // Setiap kali nilainya berubah, tampilan HTML yang memakai variabel ini otomatis diperbarui.
  let email = $state("");
  let password = $state("");
  let errorMessage = $state("");
  let successMessage = $state("");
  let isLoading = $state(false);

  // Handler saat tombol "Masuk" ditekan
  async function handleSubmit(event: SubmitEvent) {
    // Mencegah halaman refresh otomatis saat form dikirim (perilaku bawaan HTML)
    event.preventDefault();
    errorMessage = "";
    successMessage = "";

    // Validasi dasar di sisi frontend
    if (!email.trim() || !password.trim()) {
      errorMessage = "Email dan password wajib diisi.";
      return;
    }

    if (password.length < 8) {
      errorMessage = "Password minimal 8 karakter.";
      return;
    }

    // Simulasi proses login (dummy handler)
    isLoading = true;
    await new Promise((resolve) => setTimeout(resolve, 600));
    isLoading = false;

    successMessage = `Berhasil simulasi masuk sebagai ${email}`;
    console.log("Data login:", { email, password });
  }

  // Handler placeholder untuk tombol Google
  function handleGoogleLogin() {
    errorMessage = "";
    successMessage =
      "Tombol Masuk dengan Google ditekan (belum dihubungkan ke OAuth).";
  }
</script>

<!-- space-y-4 memberi jarak vertikal 16px antar elemen agar form muat 1 layar tanpa scroll -->
<form onsubmit={handleSubmit} class="space-y-4" novalidate>
  <!-- Input Email -->
  <div>
    <label for="email" class="block text-sm font-medium text-[#15284B]">
      Email
    </label>
    <!--
      bind:value menghubungkan isi kotak input dengan variabel `email` dua arah:
      user mengetik -> variabel berubah, variabel diubah di kode -> isi input ikut berubah.
    -->
    <input
      id="email"
      type="email"
      bind:value={email}
      placeholder="Masukkan email Anda"
      autocomplete="email"
      class="mt-1.5 w-full rounded-lg border border-slate-300 bg-white px-3.5 py-2.5 text-sm text-slate-800 placeholder:text-slate-400 focus:border-[#15284B] focus:outline-none focus:ring-2 focus:ring-[#15284B]/15"
    />
  </div>

  <!-- Input Password (dipisah ke komponen sendiri agar file ini tetap ringkas) -->
  <PasswordInput bind:value={password} />

  <!-- Pesan Error / Sukses (hanya dirender jika ada teksnya) -->
  {#if errorMessage}
    <p class="rounded-lg bg-red-50 px-3 py-2 text-xs font-medium text-red-600">
      {errorMessage}
    </p>
  {/if}

  {#if successMessage}
    <p class="rounded-lg bg-emerald-50 px-3 py-2 text-xs font-medium text-emerald-700">
      {successMessage}
    </p>
  {/if}

  <!-- Tombol Utama: Masuk -->
  <button
    type="submit"
    disabled={isLoading}
    class="w-full cursor-pointer rounded-lg bg-[#162C4E] py-2.5 text-sm font-semibold text-white shadow-sm transition hover:bg-[#10213B] disabled:cursor-not-allowed disabled:opacity-60"
  >
    {isLoading ? "Memproses..." : "Masuk"}
  </button>

  <!-- Garis Pembatas "atau" -->
  <div class="flex items-center gap-3 py-1">
    <!-- flex-1 membuat garis kiri & kanan otomatis memanjang mengisi ruang tersisa -->
    <div class="h-px flex-1 bg-slate-200"></div>
    <span class="text-xs text-slate-400">atau</span>
    <div class="h-px flex-1 bg-slate-200"></div>
  </div>

  <!-- Tombol Login Google -->
  <GoogleButton onclick={handleGoogleLogin} />
</form>
