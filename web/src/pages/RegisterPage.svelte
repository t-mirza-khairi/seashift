<script lang="ts">
  import AuthLayout from "../components/login/AuthLayout.svelte";
  import RegisterForm from "../components/register/RegisterForm.svelte";

  let {
    onNavigate,
  }: {
    onNavigate?: (path: string) => void;
  } = $props();
</script>

<AuthLayout
  title="Daftar"
  description="Buat akun baru untuk mulai menggunakan Seashift"
  switchText="Sudah punya akun?"
  switchLabel="Masuk"
  switchPath="/masuk"
  {onNavigate}
>
  <RegisterForm onSuccess={() => onNavigate?.("/masuk")} />
</AuthLayout>
