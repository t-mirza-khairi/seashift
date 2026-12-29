const TIME_ZONE = "Asia/Jakarta";

const dayKey = new Intl.DateTimeFormat("en-CA", { timeZone: TIME_ZONE, dateStyle: "short" });
const time = new Intl.DateTimeFormat("id-ID", { timeZone: TIME_ZONE, hour: "2-digit", minute: "2-digit", hour12: false });
const day = new Intl.DateTimeFormat("id-ID", { timeZone: TIME_ZONE, day: "numeric", month: "short" });
const tripDate = new Intl.DateTimeFormat("id-ID", {
  timeZone: TIME_ZONE,
  weekday: "short",
  day: "numeric",
  month: "short",
  year: "numeric",
});
const rupiah = new Intl.NumberFormat("id-ID", { style: "currency", currency: "IDR", maximumFractionDigits: 0 });

// Intl dapat memakai spasi khusus (U+00A0, U+202F); samakan agar teks stabil.
const plain = (text: string) => text.replace(/[  ]/g, " ");

/** "08.00 WIB" untuk hari ini (menurut WIB), "23 Des, 08.00 WIB" untuk hari lain. */
export function formatWib(iso: string, now: Date = new Date()): string {
  const at = new Date(iso);
  const clock = plain(time.format(at)).replace(":", ".");
  if (dayKey.format(at) === dayKey.format(now)) return `${clock} WIB`;
  return `${plain(day.format(at))}, ${clock} WIB`;
}

/** "30 Des" dalam WIB */
export function formatShortDay(iso: string): string | null {
  const ms = Date.parse(iso);
  return Number.isNaN(ms) ? null : plain(day.format(ms));
}

/** "Kam, 31 Des 2026" */
export function formatTripDate(iso: string): string {
  const ms = Date.parse(iso);
  return Number.isNaN(ms) ? "—" : plain(tripDate.format(ms));
}

/** "08.00 WIB" */
export function formatTripTime(iso: string): string {
  const ms = Date.parse(iso);
  return Number.isNaN(ms) ? "—" : `${plain(time.format(ms)).replace(":", ".")} WIB`;
}

/** "Rp1.250.000" */
export function formatRupiah(amount: number): string {
  return plain(rupiah.format(amount)).replace("Rp ", "Rp");
}
