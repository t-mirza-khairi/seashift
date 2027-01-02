// Salinan skema Kasus dari docs/openapi.yml. Nama field mengikuti API (snake_case).
// Rupiah = bilangan bulat tanpa desimal.

export type CaseStatus =
  | "draft"
  | "submitted"
  | "approved"
  | "awaiting_responses"
  | "done"
  | "rejected"
  | "needs_manual_handling";

export type TriggerKind = "bmkg_warning" | "sailing_notice" | "storm_simulation";

export type TripOptionKind = "postpone" | "swap_vessel" | "reroute" | "cancel";

export type OutboxMessage = {
  id: string;
  participant_name: string;
  kind: "initial" | "reminder";
  body: string;
  wa_url: string;
  sent_at: string | null;
};

export type TraceTool =
  | "find_affected_trips"
  | "find_weather_window"
  | "check_spare_vessels"
  | "list_alternative_routes"
  | "simulate_cash"
  | "submit_for_approval"
  | "read_notice";

/** event: step pada GET /api/cases/{id}/events */
export type TraceStep = {
  case_id: string;
  seq: number;
  tool: TraceTool;
  args_summary: string;
  result_summary: string;
  reason: string;
  at: string;
};

/** event: status pada GET /api/cases/{id}/events */
export type CaseStatusEvent = {
  case_id: string;
  status: CaseStatus;
  reason?: string;
};
