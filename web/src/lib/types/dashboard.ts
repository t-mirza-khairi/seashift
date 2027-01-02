import type { CaseItem, WeatherSnapshot } from "../../components/dashboard/dashboardData";
import type { WeatherWarning } from "../api/weather";

// Model tampilan. Kolom pelengkap (mis. foto, nama kapal) berasal dari data terkait.
export type TripRow = {
  id: string;
  name: string;
  vessel: string;
  departure_at: string;
  date: string;
  passengers: number;
  affected: boolean;
  photo: 0 | 1 | 2 | 3;
};

export type CaseSummary = CaseItem & {
  status: "draft" | "submitted" | "approved" | "awaiting_responses" | "done" | "rejected" | "needs_manual_handling";
  tripNames?: string[];
  nextDepartureLabel?: string | null;
  lastTriggerLabel?: string;
};

export type TraceRow = {
  case_id: string;
  seq: number;
  at: string;
  title: string;
  result_summary: string;
  failed: boolean;
};

export type ActivityState = "loading" | "ready" | "error";

// windSpeed null bila sumber tidak memberi data angin (backend saat ini belum mengirimnya).
export type WeatherCardData = Omit<WeatherSnapshot, "windSpeed"> & {
  windSpeed: string | null;
  fetched_at: string | null;
  stale: boolean;
  warnings: WeatherWarning[];
};

export type WeatherSlide = WeatherCardData & {
  id: string;
  tripId?: string;
  tripName?: string;
  vesselName?: string;
  vesselMaxWaveM?: number;
  departureAt?: string;
  departureLabel?: string;
  seaAreaCode?: string;
  affectedByWave?: boolean;
};

export type SearchEntry = {
  label: string;
  detail: string;
  path: string;
};

export type NotificationItem = {
  id: string;
  label: string;
  detail: string;
  path: string;
  tone: "info" | "warning" | "danger";
};

export type TripFilter = "Semua Trip" | "Terdampak" | "Terjadwal";
export type OverviewData = {
  cases: CaseSummary[];
  trips: TripRow[];
  activities: TraceRow[];
  activityState: ActivityState;
  weather: WeatherCardData;
};
