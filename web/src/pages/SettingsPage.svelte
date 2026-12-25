<script lang="ts">
  import Card from "../components/ui/Card.svelte";
  import Badge from "../components/ui/Badge.svelte";
  import InviteAdminCard from "../components/settings/InviteAdminCard.svelte";
  import type { AuthSession, UserRole } from "../lib/api/auth";

  let {
    session = null,
    role,
  }: {
    session?: AuthSession | null;
    role?: UserRole;
  } = $props();

  const effectiveRole = $derived(session?.user.role ?? role ?? "owner");
  const live = $derived(session !== null);
</script>

<div class="grid grid-cols-1 gap-5">
  <p class="text-sm text-[var(--ss-muted)]">
    Kelola profil Operator dan akses tim untuk {session?.operator.name ?? "Sabang Explorer"}.
  </p>

  <Card>
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div>
        <h2 class="text-base font-bold text-[var(--ss-coastal)]">
          {session?.operator.name ?? "Sabang Explorer"}
        </h2>
        <p class="mt-1 text-sm text-[var(--ss-muted)]">
          {effectiveRole === "owner" ? "Owner" : "Admin Ops"} · {session?.user.email ?? "Profil simulasi"}
        </p>
      </div>
      <Badge tone={live ? "success" : "info"}>
        {live ? "Sesi aktif" : "Mode simulasi"}
      </Badge>
    </div>
  </Card>

  <InviteAdminCard role={effectiveRole} {live} />
</div>
