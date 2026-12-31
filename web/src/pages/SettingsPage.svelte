<script lang="ts">
  import Card from "../components/ui/Card.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import InviteAdminCard from "../components/settings/InviteAdminCard.svelte";
  import CancellationPolicyCard from "../components/settings/CancellationPolicyCard.svelte";
  import type { AuthSession, UserRole } from "../lib/api/auth";

  let {
    session = null,
    role,
  }: {
    session?: AuthSession | null;
    role?: UserRole;
  } = $props();

  const effectiveRole = $derived<UserRole>(session?.user.role ?? role ?? "admin_ops");
  const live = $derived(session !== null);
</script>

<div class="grid grid-cols-1 gap-5">
  <p class="text-sm text-[var(--ss-muted)]">
    Kelola profil Operator dan akses tim untuk {session?.operator.name ?? "Operator"}.
  </p>

  <Card>
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <h2 class="text-base font-bold text-[var(--ss-coastal)]">
          {session?.operator.name ?? "Operator"}
        </h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">
          {effectiveRole === "owner" ? "Owner" : "Admin Ops"} · {session?.user.email ?? "Belum masuk"}
        </p>
      </div>
      <Badge tone={live ? "success" : "warning"}>
        {live ? "Sesi aktif" : "Belum masuk"}
      </Badge>
    </div>
  </Card>

  <CancellationPolicyCard role={effectiveRole} {live} />

  <InviteAdminCard role={effectiveRole} {live} />
</div>
