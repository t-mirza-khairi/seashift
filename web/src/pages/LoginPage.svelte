<script lang="ts">
  import AuthLayout from "../components/login/AuthLayout.svelte";
  import LoginForm from "../components/login/LoginForm.svelte";

  let {
    onNavigate,
  }: {
    onNavigate?: (path: string) => void;
  } = $props();
</script>

<AuthLayout
  title="Masuk"
  description="Silakan masuk ke akun Anda"
  switchText="Belum punya akun?"
  switchLabel="Daftar"
  switchPath="/daftar"
  {onNavigate}
>
  <LoginForm onSuccess={() => onNavigate?.("/dashboard")} />
</AuthLayout>
