import type { OptionLinkView } from "../types/followup";

// Tautan Opsi contoh. Token berawalan "demo-" tidak pernah dikirim ke API.
// Tenggat dihitung dari waktu sekarang agar pratinjau "masih terbuka" tetap terbuka.
const HOUR = 3_600_000;

type DemoLink = Omit<OptionLinkView, "deadline"> & { deadlineInHours: number };

const links: Record<string, DemoLink> = {
  "demo-ganti-kapal": {
    first_name: "Rina",
    decision: { kind: "swap_vessel", new_departure_at: null },
    allowed_choices: ["join", "voucher", "refund"],
    refund_amount: 750_000,
    voucher_amount: 825_000,
    current_choice: null,
    is_default: false,
    deadlineInHours: 30,
  },
  "demo-tunda": {
    first_name: "Bayu",
    decision: { kind: "postpone", new_departure_at: "2026-12-28T01:00:00Z" },
    allowed_choices: ["join", "voucher", "refund"],
    refund_amount: 1_250_000,
    voucher_amount: 1_375_000,
    current_choice: "join",
    is_default: false,
    deadlineInHours: 20,
  },
  "demo-batal": {
    first_name: "Sari",
    decision: { kind: "cancel", new_departure_at: null },
    allowed_choices: ["voucher", "refund"],
    refund_amount: 600_000,
    voucher_amount: 660_000,
    current_choice: null,
    is_default: false,
    deadlineInHours: 10,
  },
  "demo-lewat-tenggat": {
    first_name: "Dimas",
    decision: { kind: "reroute", new_departure_at: null },
    allowed_choices: ["join", "voucher", "refund"],
    refund_amount: 1_250_000,
    voucher_amount: 1_375_000,
    current_choice: "refund",
    is_default: false,
    deadlineInHours: -5,
  },
  "demo-pilihan-bawaan": {
    first_name: "Ayu",
    decision: { kind: "cancel", new_departure_at: null },
    allowed_choices: ["voucher", "refund"],
    refund_amount: 600_000,
    voucher_amount: 660_000,
    current_choice: null,
    is_default: false,
    deadlineInHours: -2,
  },
};

export function demoOptionLink(token: string, now: Date = new Date()): OptionLinkView | undefined {
  const link = links[token];
  if (!link) return undefined;
  const { deadlineInHours, ...view } = link;
  return { ...view, deadline: new Date(now.getTime() + deadlineInHours * HOUR).toISOString() };
}

export const DEMO_OPTION_TOKENS = Object.keys(links);
