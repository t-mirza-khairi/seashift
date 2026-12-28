import { apiRequest } from "./client";

export type VesselType = "open_deck" | "cabin" | "speedboat";

export interface VesselInput {
  name: string;
  vessel_type: VesselType;
  capacity: number;
  max_wave_m: number;
}

export interface Vessel extends VesselInput {
  id: string;
}

export interface SeaArea {
  code: string;
  name: string;
}

export interface DestinationInput {
  name: string;
  sea_area_code: string;
}

export interface Destination extends DestinationInput {
  id: string;
}

export interface RouteInput {
  name: string;
  destination_ids: string[];
  extra_cost: number;
}

export interface Route extends RouteInput {
  id: string;
}

export interface VendorCost {
  name: string;
  amount: number;
  refundable: boolean;
}

export interface TripInput {
  route_id: string;
  vessel_id: string;
  departure_at: string;
  vendor_costs?: VendorCost[];
}

export type TripStatus = "scheduled" | "postponed" | "cancelled";

export interface Trip {
  id: string;
  route_id: string;
  vessel_id: string;
  departure_at: string;
  status: TripStatus;
  vendor_costs: VendorCost[];
}

export interface ParticipantInput {
  name: string;
  whatsapp: string;
  amount_paid: number;
  return_date: string | null;
}

export interface Participant extends ParticipantInput {
  id: string;
  trip_id: string;
}

export type CancelDefaultChoice = "voucher" | "refund";

export interface CancellationPolicy {
  weather_refund_pct: number;
  voucher_value_pct: number;
  voucher_valid_days: number;
  cancel_default_choice: CancelDefaultChoice;
}

export type CsvImportKind = "trips" | "participants";

export interface CsvFailedRow {
  row: number;
  reason: string;
}

export interface CsvImportResult {
  imported: number;
  failed: CsvFailedRow[];
}

export const VESSEL_TYPE_LABELS: Record<VesselType, string> = {
  open_deck: "Open Deck",
  cabin: "Kabin",
  speedboat: "Speedboat",
};

export const TRIP_STATUS_LABELS: Record<TripStatus, string> = {
  scheduled: "Terjadwal",
  postponed: "Ditunda",
  cancelled: "Dibatalkan",
};

export const KNOWN_SEA_AREAS = [
  { code: "P.A.04", name: "Perairan Sabang Banda Aceh" },
] as const;

// Konversi ISO UTC <-> input datetime-local dalam WIB (+07:00).
const WIB_OFFSET_MS = 7 * 60 * 60 * 1000;

export function isoToWibLocalInput(iso: string): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return "";
  return new Date(ms + WIB_OFFSET_MS).toISOString().slice(0, 16);
}

export function wibLocalInputToIso(localValue: string): string {
  const trimmed = localValue.trim();
  if (!trimmed) return "";
  const withSeconds = trimmed.length === 16 ? `${trimmed}:00` : trimmed;
  const date = new Date(`${withSeconds}+07:00`);
  if (Number.isNaN(date.getTime())) return trimmed;
  return date.toISOString();
}

// ---------- Kapal ----------

export function listVessels(signal?: AbortSignal): Promise<Vessel[]> {
  return apiRequest<Vessel[]>("/api/vessels", { signal });
}

export function createVessel(input: VesselInput): Promise<Vessel> {
  return apiRequest<Vessel>("/api/vessels", { method: "POST", body: input });
}

export function updateVessel(id: string, input: VesselInput): Promise<Vessel> {
  return apiRequest<Vessel>(`/api/vessels/${encodeURIComponent(id)}`, {
    method: "PUT",
    body: input,
  });
}

export function deleteVessel(id: string): Promise<void> {
  return apiRequest<void>(`/api/vessels/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });
}

// ---------- Perairan BMKG ----------

export function listSeaAreas(signal?: AbortSignal): Promise<SeaArea[]> {
  return apiRequest<SeaArea[]>("/api/sea-areas", { signal });
}

// ---------- Destinasi ----------

export function listDestinations(signal?: AbortSignal): Promise<Destination[]> {
  return apiRequest<Destination[]>("/api/destinations", { signal });
}

export function createDestination(input: DestinationInput): Promise<Destination> {
  return apiRequest<Destination>("/api/destinations", { method: "POST", body: input });
}

export function updateDestination(id: string, input: DestinationInput): Promise<Destination> {
  return apiRequest<Destination>(`/api/destinations/${encodeURIComponent(id)}`, {
    method: "PUT",
    body: input,
  });
}

export function deleteDestination(id: string): Promise<void> {
  return apiRequest<void>(`/api/destinations/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });
}

// ---------- Rute ----------

export function listRoutes(signal?: AbortSignal): Promise<Route[]> {
  return apiRequest<Route[]>("/api/routes", { signal });
}

export function createRoute(input: RouteInput): Promise<Route> {
  return apiRequest<Route>("/api/routes", { method: "POST", body: input });
}

export function updateRoute(id: string, input: RouteInput): Promise<Route> {
  return apiRequest<Route>(`/api/routes/${encodeURIComponent(id)}`, {
    method: "PUT",
    body: input,
  });
}

export function deleteRoute(id: string): Promise<void> {
  return apiRequest<void>(`/api/routes/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });
}

// ---------- Trip ----------

export function listTrips(signal?: AbortSignal): Promise<Trip[]> {
  return apiRequest<Trip[]>("/api/trips", { signal });
}

export function createTrip(input: TripInput): Promise<Trip> {
  return apiRequest<Trip>("/api/trips", { method: "POST", body: input });
}

export function updateTrip(id: string, input: TripInput): Promise<Trip> {
  return apiRequest<Trip>(`/api/trips/${encodeURIComponent(id)}`, {
    method: "PUT",
    body: input,
  });
}

export function deleteTrip(id: string): Promise<void> {
  return apiRequest<void>(`/api/trips/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });
}

// ---------- Peserta ----------

export function listParticipants(tripId: string, signal?: AbortSignal): Promise<Participant[]> {
  return apiRequest<Participant[]>(`/api/trips/${encodeURIComponent(tripId)}/participants`, {
    signal,
  });
}

export function createParticipant(tripId: string, input: ParticipantInput): Promise<Participant> {
  return apiRequest<Participant>(`/api/trips/${encodeURIComponent(tripId)}/participants`, {
    method: "POST",
    body: input,
  });
}

export function updateParticipant(id: string, input: ParticipantInput): Promise<Participant> {
  return apiRequest<Participant>(`/api/participants/${encodeURIComponent(id)}`, {
    method: "PUT",
    body: input,
  });
}

export function deleteParticipant(id: string): Promise<void> {
  return apiRequest<void>(`/api/participants/${encodeURIComponent(id)}`, {
    method: "DELETE",
  });
}

// ---------- Kebijakan Pembatalan ----------

export function getCancellationPolicy(signal?: AbortSignal): Promise<CancellationPolicy> {
  return apiRequest<CancellationPolicy>("/api/cancellation-policy", { signal });
}

export function updateCancellationPolicy(input: CancellationPolicy): Promise<CancellationPolicy> {
  return apiRequest<CancellationPolicy>("/api/cancellation-policy", {
    method: "PUT",
    body: input,
  });
}

// ---------- Impor CSV ----------

export function importCsv(kind: CsvImportKind, file: File): Promise<CsvImportResult> {
  const form = new FormData();
  form.append("kind", kind);
  form.append("file", file);
  return apiRequest<CsvImportResult>("/api/import/csv", {
    method: "POST",
    body: form,
    timeoutMs: 30_000,
  });
}
