<script lang="ts">
  import { onMount } from "svelte";
  import AuthLayout from "../components/login/AuthLayout.svelte";
  import JoinForm from "../components/join/JoinForm.svelte";

  let { onNavigate }: { onNavigate?: (path: string) => void } = $props();

  const params = new URLSearchParams(window.location.search);
  const token = (params.get("token") ?? "").trim();

  onMount(() => {
    if (!params.has("token")) return;
    params.delete("token");
    const nextSearch = params.toString();
    const cleanUrl = `${window.location.pathname}${nextSearch ? `?${nextSearch}` : ""}${window.location.hash}`;
    window.history.replaceState(window.history.state, "", cleanUrl);
  });
</script>

<svelte:head>
  <meta name="robots" content="noindex" />
</svelte:head>

<AuthLayout
  title="Gabung sebagai Admin Ops"
  description="Buat akun Anda untuk menerima undangan Operator."
  switchText="Sudah punya akun?"
  switchLabel="Masuk"
  switchPath="/masuk"
  {onNavigate}
>
  <JoinForm {token} onSuccess={() => onNavigate?.("/dashboard")} />
</AuthLayout>
