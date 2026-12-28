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

/** Satu baris GET /api/cases */
export type CaseListItem = {
  id: string;
  status: CaseStatus;
  trigger_kind: TriggerKind;
  trip_count: number;
  created_at: string;
};

export type Scenario = {
  held: number;
  out: number;
  vendor_lost: number;
};

export type CashSimulation = {
  all_join: Scenario;
  all_refund: Scenario;
  mixed: Scenario;
};

export type TripOptionKind = "postpone" | "swap_vessel" | "reroute" | "cancel";

export type TripOption = {
  id: string;
  kind: TripOptionKind;
  summary: string;
  new_departure_at: string | null;
  new_vessel_id: string | null;
  new_route_id: string | null;
  cash_simulation: CashSimulation;
};

export type OutboxMessage = {
  id: string;
  participant_name: string;
  kind: "initial" | "reminder";
  body: string;
  wa_url: string;
  sent_at: string | null;
};

export type CaseTrip = {
  trip_id: string;
  departure_at: string;
  options: TripOption[];
  /** trip_option_id terpilih (Keputusan Trip) */
  decision: string | null;
};

/** GET /api/cases/{id} */
export type CaseDetail = {
  id: string;
  status: CaseStatus;
  response_deadline: string | null;
  trips: CaseTrip[];
  messages: OutboxMessage[];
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
