import type { TripRow } from "../types/dashboard";

// Jadwal sintetis V4, ditampilkan dalam WIB di daftar dan pencarian.
const schedule: Omit<TripRow, "date">[] = [
  { id: "TRP-01", name: "Snorkeling Rubiah", vessel: "KM Bahari 01", departure_at: "2026-12-22T08:00:00+07:00", passengers: 12, affected: true, photo: 0 },
  { id: "TRP-02", name: "Diving Rondo", vessel: "KM Pesona", departure_at: "2026-12-22T09:00:00+07:00", passengers: 8, affected: true, photo: 1 },
  { id: "TRP-03", name: "Sabang Explorer", vessel: "KM Andalas", departure_at: "2026-12-23T07:00:00+07:00", passengers: 12, affected: true, photo: 2 },
  { id: "TRP-04", name: "Jelajah Iboih", vessel: "KM Tirta", departure_at: "2026-12-23T10:00:00+07:00", passengers: 9, affected: false, photo: 3 },
  { id: "TRP-05", name: "Sunset Sabang", vessel: "KM Bahari 02", departure_at: "2026-12-23T16:00:00+07:00", passengers: 14, affected: false, photo: 0 },
  { id: "TRP-06", name: "Wisata Pulau Weh", vessel: "KM Indah", departure_at: "2026-12-24T07:30:00+07:00", passengers: 10, affected: false, photo: 1 },
  { id: "TRP-07", name: "Teluk Balohan", vessel: "KM Pesona", departure_at: "2026-12-24T11:00:00+07:00", passengers: 7, affected: false, photo: 2 },
  { id: "TRP-08", name: "Pesisir Gapang", vessel: "KM Tirta", departure_at: "2026-12-24T15:00:00+07:00", passengers: 8, affected: false, photo: 3 },
];

const formatter = new Intl.DateTimeFormat("id-ID", {
  timeZone: "Asia/Jakarta", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit",
});

export const dashboardTrips: TripRow[] = schedule.map(trip => ({
  ...trip,
  date: formatter.format(new Date(trip.departure_at)).replace(/,? (?:pukul )?(?=\d{2}[.:])/, " · "),
}));
