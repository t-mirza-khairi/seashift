import { render } from "svelte/server";
import { expect, it } from "vitest";
import StatisticsCards from "./StatisticsCards.svelte";
import type { UserRole } from "../../lib/api/auth";
import { countPendingApprovals } from "../../lib/approval";
import type { CaseSummary, OverviewData } from "../../lib/types/dashboard";

const cases = [
  { id: "lengkap", status: "draft" },
  { id: "belum-lengkap", status: "draft" },
  { id: "diajukan", status: "submitted" },
] as CaseSummary[];

function cardValue(role: UserRole, label: string): string | undefined {
  const { body } = render(StatisticsCards, {
    props: {
      data: { cases, trips: [], activities: [] } as unknown as OverviewData,
      role,
      pendingApprovals: countPendingApprovals(cases, role, new Set(["lengkap"])),
      onSelect: () => {},
    },
  });
  return new RegExp(`${label}(?:<!--.*?-->)*<strong[^>]*>(\\d+)</strong>`).exec(body)?.[1];
}

it("kartu keputusan memakai angka yang sama dengan menu Persetujuan", () => {
  // Owner: draf lengkap dan yang diajukan. Draf yang belum lengkap tidak dihitung.
  expect(cardValue("owner", "Perlu keputusan")).toBe("2");
  // Admin Ops: semua draf.
  expect(cardValue("admin_ops", "Perlu diajukan")).toBe("2");
});
