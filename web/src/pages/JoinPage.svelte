<script lang="ts">
  import BrandLogo from "../components/login/BrandLogo.svelte";
  import JoinForm from "../components/join/JoinForm.svelte";
  import Card from "../components/ui/Card.svelte";
  import "../styles/dashboard.css";

  let { onNavigate }: { onNavigate?: (path: string) => void } = $props();

  const token = new URLSearchParams(window.location.search).get("token") ?? "";
</script>

<main class="ss-dashboard flex min-h-dvh items-center justify-center px-4 py-8">
  <Card class="w-full max-w-sm !p-6">
    <div class="flex justify-center">
      <BrandLogo align="center" {onNavigate} />
    </div>

    <header class="mt-5 text-center">
      <h1 class="text-xl font-bold text-[var(--ss-coastal)]">Gabung sebagai Admin Ops</h1>
      <p class="mt-1 text-xs text-[var(--ss-muted)]">
        Buat akun Anda untuk menerima undangan Operator.
      </p>
    </header>

    <div class="mt-6">
      <JoinForm {token} onSuccess={() => onNavigate?.("/dashboard")} />
    </div>

    <p class="mt-5 text-center text-xs text-[var(--ss-muted)]">
      Sudah punya akun?
      <a
        href="/masuk"
        onclick={(e) => {
          if (!onNavigate) return;
          e.preventDefault();
          onNavigate("/masuk");
        }}
        class="font-semibold text-[var(--ss-ocean)] hover:underline"
      >
        Masuk
      </a>
    </p>
  </Card>
</main>
