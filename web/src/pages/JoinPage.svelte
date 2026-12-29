<script lang="ts">
  import AuthLayout from "../components/login/AuthLayout.svelte";
  import JoinForm from "../components/join/JoinForm.svelte";

  let { onNavigate }: { onNavigate?: (path: string) => void } = $props();

  const token = new URLSearchParams(window.location.search).get("token") ?? "";
</script>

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
