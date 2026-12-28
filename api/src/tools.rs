use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};
use std::collections::{HashMap, HashSet};

use crate::affected::{self, Destination, Reason, SailingNotice, Trip};
use crate::agent::{ToolExecutor, ToolOutput};
use crate::cash::{
    self, CancellationPolicy, CashScenario, CashSimulation, Participant, ParticipantChoice,
    TripOptionKind, VendorCost,
};
use crate::reschedule::{
    self, ScheduledTrip, SpareVessel, SpareVesselQuery, TripStatus, Vessel, wib_date,
};
use crate::{notice, weather::Warning};

pub struct AgentTools {
    pool: PgPool,
    now: DateTime<Utc>,
    simulated_warnings: Vec<Warning>,
}

impl AgentTools {
    pub fn new(pool: PgPool, now: DateTime<Utc>) -> Self {
        Self {
            pool,
            now,
            simulated_warnings: Vec::new(),
        }
    }

    pub fn with_warnings(
        pool: PgPool,
        now: DateTime<Utc>,
        simulated_warnings: Vec<Warning>,
    ) -> Self {
        Self {
            pool,
            now,
            simulated_warnings,
        }
    }
}

impl ToolExecutor for AgentTools {
    async fn execute(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        name: &str,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        match name {
            "find_affected_trips" => self.find_affected_trips(operator_id, case_id, args).await,
            "simulate_cash" => self.simulate_cash(operator_id, case_id, args).await,
            "submit_for_approval" => self.submit_for_approval(operator_id, case_id, args).await,
            "read_notice" => notice::read_notice(&self.pool, operator_id, args).await,
            "list_alternative_routes" => {
                self.list_alternative_routes(operator_id, case_id, args)
                    .await
            }
            "find_weather_window" => self.find_weather_window(operator_id, case_id, args).await,
            "check_spare_vessels" => self.check_spare_vessels(operator_id, args).await,
            other => Err(format!("tool {other} belum tersedia")),
        }
    }
}

type WarningRow = (String, String, f64, DateTime<Utc>, DateTime<Utc>);
type TripRow = (Uuid, DateTime<Utc>, Uuid, String, f64, Vec<Uuid>);

fn db_err(context: &str, err: sqlx::Error) -> String {
    format!("gagal {context}: {err}")
}

fn parse_trip_status(raw: &str) -> Result<TripStatus, String> {
    match raw {
        "scheduled" => Ok(TripStatus::Scheduled),
        "postponed" => Ok(TripStatus::Postponed),
        "cancelled" => Ok(TripStatus::Cancelled),
        other => Err(format!("status Trip tidak dikenal: {other}")),
    }
}

fn required_wave_m(trip: &Trip, warnings: &[Warning]) -> f64 {
    warnings
        .iter()
        .filter(|w| {
            w.valid_from <= trip.departure_at
                && trip.departure_at < w.valid_until
                && w.wave_max_m.is_finite()
                && trip
                    .destinations
                    .iter()
                    .any(|d| d.sea_area_name == w.sea_area_name)
        })
        .map(|w| w.wave_max_m)
        .fold(0.0_f64, f64::max)
}

impl AgentTools {
    async fn load_trigger_inputs(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
    ) -> Result<(Option<Vec<Warning>>, Vec<SailingNotice>), String> {
        let (kind, snapshot_id, notice_id, simulated_warnings): (
            String,
            Option<Uuid>,
            Option<Uuid>,
            Option<Value>,
        ) = sqlx::query_as(
            "SELECT t.kind, t.snapshot_id, t.notice_id, t.simulated_warnings
             FROM cases c JOIN triggers t ON t.operator_id = c.operator_id AND t.id = c.trigger_id
             WHERE c.operator_id = $1 AND c.id = $2
            ",
        )
        .bind(operator_id)
        .bind(case_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err("muat pemicu kasus", e))?
        .ok_or("Kasus tidak ditemukan")?;

        let db_warnings = if let Some(sid) = snapshot_id {
            let rows: Vec<WarningRow> = sqlx::query_as(
                "SELECT w.sea_area_name, w.category, w.wave_max_m::float8, w.valid_from, w.valid_until
                                 FROM weather_warnings w JOIN weather_snapshots s ON s.id = w.snapshot_id
                                 WHERE w.snapshot_id = $1 AND s.ok",
            ).bind(sid).fetch_all(&self.pool).await.map_err(|e| db_err("muat peringatan BMKG", e))?;
            Some(
                rows.into_iter()
                    .map(
                        |(sea_area_name, category, wave_max_m, valid_from, valid_until)| Warning {
                            sea_area_name,
                            category,
                            wave_max_m,
                            valid_from,
                            valid_until,
                        },
                    )
                    .collect(),
            )
        } else if kind == "storm_simulation" {
            match simulated_warnings {
                Some(raw) => Some(
                    serde_json::from_value(raw)
                        .map_err(|e| format!("gagal baca peringatan Simulasi Badai: {e}"))?,
                ),
                None => None,
            }
        } else {
            Some(Vec::new())
        };

        let mut notices = Vec::new();
        if let Some(nid) = notice_id
            && let Some((closed_destination_ids, closed_vessel_types, valid_from, valid_until)) =
                sqlx::query_as(
                    "SELECT closed_destination_ids, closed_vessel_types, valid_from, valid_until
                 FROM sailing_notices WHERE operator_id = $1 AND id = $2 AND status = 'confirmed'",
                )
                .bind(operator_id)
                .bind(nid)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| db_err("muat maklumat", e))?
        {
            notices.push(SailingNotice {
                closed_destination_ids,
                closed_vessel_types,
                valid_from,
                valid_until,
            });
        }
        Ok((db_warnings, notices))
    }
}

fn affected_trip_json(a: &affected::AffectedTrip) -> Value {
    let worst_wave = a
        .reasons
        .iter()
        .filter_map(|r| match r {
            Reason::Wave {
                wave_max_m,
                vessel_max_wave_m,
                ..
            } => Some((*wave_max_m, *vessel_max_wave_m)),
            _ => None,
        })
        .max_by(|x, y| x.0.total_cmp(&y.0));
    if let Some((wave_max_m, vessel_max_wave_m)) = worst_wave {
        return json!({"trip_id": a.trip_id, "departure_at": a.departure_at.to_rfc3339(),
            "vessel_id": a.vessel_id, "reason": "wave",
            "wave_max_m": wave_max_m, "vessel_max_wave_m": vessel_max_wave_m
        });
    }

    let reason = match a.reasons.first() {
        Some(Reason::NoticeDestination { .. }) => "notice_destination",
        _ => "notice_vessel_type",
    };
    json!({"trip_id": a.trip_id, "departure_at": a.departure_at.to_rfc3339(), "vessel_id": a.vessel_id, "reason": reason})
}

impl AgentTools {
    async fn find_affected_trips(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        let horizon_hours = args
            .get("horizon_hours")
            .and_then(Value::as_i64)
            .ok_or("horizon_hours wajib integer")?;
        let (db_warnings, notices) = self.load_trigger_inputs(operator_id, case_id).await?;
        let warnings = db_warnings.as_deref().unwrap_or(&self.simulated_warnings);

        let rows: Vec<TripRow> = sqlx::query_as(
            "SELECT t.id, t.departure_at, t.vessel_id, v.vessel_type, v.max_wave_m::float8, r.destination_ids
                         FROM case_trips ct
                         JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
                         JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
                         JOIN routes r ON r.operator_id = t.operator_id AND r.id = t.route_id
                         WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.active
                           AND t.status <> 'cancelled' AND t.departure_at >= $3 AND t.departure_at <= $4
                         ORDER BY t.departure_at, t.id",
        )
        .bind(operator_id).bind(case_id).bind(self.now).bind(self.now + TimeDelta::hours(horizon_hours))
        .fetch_all(&self.pool).await.map_err(|e| db_err("muat Trip Kasus", e))?;

        let dests: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
            "SELECT d.id, s.name FROM destinations d JOIN sea_areas s ON s.code = d.sea_area_code WHERE d.operator_id = $1",
        ).bind(operator_id).fetch_all(&self.pool).await.map_err(|e| db_err("muat Destinasi", e))?.into_iter().collect();

        let trips: Vec<Trip> = rows
            .into_iter()
            .map(
                |(id, departure_at, vessel_id, vessel_type, vessel_max_wave_m, dest_ids)| Trip {
                    id,
                    departure_at,
                    vessel_id,
                    vessel_type,
                    vessel_max_wave_m,
                    destinations: dest_ids
                        .into_iter()
                        .filter_map(|d| {
                            dests.get(&d).map(|n| Destination {
                                id: d,
                                sea_area_name: n.clone(),
                            })
                        })
                        .collect(),
                },
            )
            .collect();

        let mut items: Vec<Value> = Vec::new();
        for a in affected::find_affected_trips(&trips, warnings, &notices, self.now) {
            let mut item = affected_trip_json(&a);
            item["participant_count"] =
                json!(self.count_trip_participants(operator_id, a.trip_id).await?);
            items.push(item);
        }
        Ok(ToolOutput {
            result_summary: format!("{} Trip Terdampak", items.len()),
            args_summary: format!("horizon {horizon_hours} jam"),
            output: json!({"trips": items}),
        })
    }
}

type ActiveTripRow = (DateTime<Utc>, Uuid, String, f64, Vec<Uuid>);
type VesselRow = (Uuid, String, i32, f64);
type ScheduledTripRow = (Uuid, DateTime<Utc>, String);

impl AgentTools {
    async fn load_active_trip(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        trip_id: Uuid,
    ) -> Result<Trip, String> {
        let (departure_at, vessel_id, vessel_type, vessel_max_wave_m, dest_ids): ActiveTripRow =
            sqlx::query_as(
                "SELECT t.departure_at, t.vessel_id, v.vessel_type, v.max_wave_m::float8, r.destination_ids
                 FROM case_trips ct
                 JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
                 JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
                 JOIN routes r ON r.operator_id = t.operator_id AND r.id = t.route_id
                 WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.trip_id = $3
                   AND ct.active AND t.status <> 'cancelled'",
            )
            .bind(operator_id)
            .bind(case_id)
            .bind(trip_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| db_err("muat Trip kasus", e))?
            .ok_or("Trip tidak ditemukan dalam kasus aktif ini")?;

        let dests: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
            "SELECT d.id, s.name FROM destinations d
             JOIN sea_areas s ON s.code = d.sea_area_code WHERE d.operator_id = $1",
        )
        .bind(operator_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat Destinasi", e))?
        .into_iter()
        .collect();

        let destinations: Vec<Destination> = dest_ids
            .iter()
            .filter_map(|d| {
                dests.get(d).map(|n| Destination {
                    id: *d,
                    sea_area_name: n.clone(),
                })
            })
            .collect();
        if destinations.is_empty() || destinations.len() != dest_ids.len() {
            return Err("Destinasi Rute Trip tidak lengkap".into());
        }

        Ok(Trip {
            id: trip_id,
            departure_at,
            vessel_id,
            vessel_type,
            vessel_max_wave_m,
            destinations,
        })
    }

    async fn find_weather_window(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        let trip_id = parse_uuid(args, "trip_id")?;
        let search_days = args
            .get("search_days")
            .and_then(Value::as_i64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("search_days wajib bilangan bulat positif")?;
        let mut trip = self.load_active_trip(operator_id, case_id, trip_id).await?;
        let (db_warnings, notices) = self.load_trigger_inputs(operator_id, case_id).await?;
        let warnings = db_warnings.as_deref().unwrap_or(&self.simulated_warnings);

        let windows =
            reschedule::find_weather_windows(&trip, warnings, &notices, search_days, self.now)
                .map_err(|e| format!("gagal cari weather window: {e:?}"))?;

        let min_capacity = self.count_trip_participants(operator_id, trip_id).await?;
        let mut items: Vec<Value> = Vec::new();
        // shortcut: dua query per tanggal (maks 30), gabungkan jika data Operator membesar.
        for w in windows {
            // Geser Trip ke tanggal calon, jam keberangkatannya tetap.
            trip.departure_at += w.date - wib_date(trip.departure_at);
            if self
                .trip_vessel_is_free(operator_id, &trip, warnings, min_capacity)
                .await?
            {
                items.push(json!({
                    "date": w.date.format("%Y-%m-%d").to_string(),
                    "wave_max_m": w.wave_max_m
                }));
            }
        }

        Ok(ToolOutput {
            args_summary: format!("Trip {trip_id}, cari {search_days} hari"),
            result_summary: format!("{} tanggal tidak terdampak dan Kapal kosong", items.len()),
            output: json!({"windows": items}),
        })
    }

    /// Dipakai saat menawarkan tanggal dan saat memvalidasi `postpone`, supaya syaratnya sama.
    async fn trip_vessel_is_free(
        &self,
        operator_id: Uuid,
        trip: &Trip,
        warnings: &[Warning],
        min_capacity: i32,
    ) -> Result<bool, String> {
        let spare = self
            .find_spare_vessels_for_operator(
                operator_id,
                wib_date(trip.departure_at),
                required_wave_m(trip, warnings),
                min_capacity,
            )
            .await?;
        Ok(spare.iter().any(|v| v.vessel_id == trip.vessel_id))
    }

    async fn find_spare_vessels_for_operator(
        &self,
        operator_id: Uuid,
        date: NaiveDate,
        min_wave_m: f64,
        min_capacity: i32,
    ) -> Result<Vec<SpareVessel>, String> {
        let v_rows: Vec<VesselRow> = sqlx::query_as(
            "SELECT id, name, capacity, max_wave_m::float8 FROM vessels WHERE operator_id = $1",
        )
        .bind(operator_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat daftar Kapal", e))?;

        let t_rows: Vec<ScheduledTripRow> = sqlx::query_as(
            "SELECT vessel_id, departure_at, status FROM trips WHERE operator_id = $1",
        )
        .bind(operator_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat daftar Trip", e))?;

        let vessels: Vec<Vessel> = v_rows
            .into_iter()
            .map(|(id, name, capacity, max_wave_m)| Vessel {
                id,
                operator_id,
                name,
                capacity,
                max_wave_m,
            })
            .collect();
        let scheduled_trips: Vec<ScheduledTrip> = t_rows
            .into_iter()
            .map(|(vessel_id, departure_at, status)| {
                Ok(ScheduledTrip {
                    operator_id,
                    vessel_id,
                    departure_at,
                    status: parse_trip_status(&status)?,
                })
            })
            .collect::<Result<_, String>>()?;

        let query = SpareVesselQuery {
            operator_id,
            date,
            min_wave_m,
            min_capacity,
        };
        reschedule::find_spare_vessels(query, &vessels, &scheduled_trips)
            .map_err(|e| format!("gagal cari Kapal cadangan: {e:?}"))
    }

    async fn check_spare_vessels(
        &self,
        operator_id: Uuid,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        let raw_date = args
            .get("date")
            .and_then(Value::as_str)
            .ok_or("date wajib diisi")?;
        let date =
            NaiveDate::parse_from_str(raw_date, "%Y-%m-%d").map_err(|_| "date harus YYYY-MM-DD")?;
        let min_wave_m = args
            .get("min_wave_m")
            .and_then(Value::as_f64)
            .ok_or("min_wave_m harus angka")?;
        let min_capacity = args
            .get("min_capacity")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .ok_or("min_capacity harus integer")?;

        let vessels = self
            .find_spare_vessels_for_operator(operator_id, date, min_wave_m, min_capacity)
            .await?;

        let items: Vec<Value> = vessels
            .iter()
            .map(|v| {
                json!({
                    "vessel_id": v.vessel_id,
                    "name": v.name,
                    "max_wave_m": v.max_wave_m,
                    "capacity": v.capacity
                })
            })
            .collect();

        Ok(ToolOutput {
            args_summary: format!("{date}, batas >= {min_wave_m} m, kapasitas >= {min_capacity}"),
            result_summary: format!("{} Kapal cadangan tersedia", items.len()),
            output: json!({"vessels": items}),
        })
    }

    async fn count_trip_participants(
        &self,
        operator_id: Uuid,
        trip_id: Uuid,
    ) -> Result<i32, String> {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM participants WHERE operator_id = $1 AND trip_id = $2",
        )
        .bind(operator_id)
        .bind(trip_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| db_err("hitung Peserta Trip", e))?;
        i32::try_from(count.max(1)).map_err(|_| "jumlah Peserta melebihi batas".into())
    }
}

struct AlternativeRoute {
    id: Uuid,
    name: String,
    extra_cost: i64,
}

type ActiveTripVessel = (Uuid, DateTime<Utc>, Uuid, String, f64);

impl AgentTools {
    async fn load_active_trip_vessel(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        trip_id: Uuid,
    ) -> Result<ActiveTripVessel, String> {
        sqlx::query_as(
            "SELECT t.route_id, t.departure_at, t.vessel_id, v.vessel_type, v.max_wave_m::float8
             FROM case_trips ct
             JOIN trips t ON t.operator_id = ct.operator_id AND t.id = ct.trip_id
             JOIN vessels v ON v.operator_id = t.operator_id AND v.id = t.vessel_id
             WHERE ct.operator_id = $1 AND ct.case_id = $2 AND ct.trip_id = $3
             AND ct.active AND t.status <> 'cancelled'",
        )
        .bind(operator_id)
        .bind(case_id)
        .bind(trip_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err("muat Trip kasus", e))?
        .ok_or_else(|| "Trip tidak ditemukan dalam kasus aktif ini".into())
    }
}

type RouteCandidateRow = (Uuid, String, Vec<Uuid>, i64);

impl AgentTools {
    async fn find_alternative_routes(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        trip_id: Uuid,
    ) -> Result<Vec<AlternativeRoute>, String> {
        let (current_route_id, departure_at, vessel_id, vessel_type, vessel_max_wave_m) = self
            .load_active_trip_vessel(operator_id, case_id, trip_id)
            .await?;

        let (db_warnings, notices) = self.load_trigger_inputs(operator_id, case_id).await?;
        let warnings = db_warnings.as_deref().unwrap_or(&self.simulated_warnings);

        let dests: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
            "SELECT d.id, s.name FROM destinations d
             JOIN sea_areas s ON s.code = d.sea_area_code WHERE d.operator_id = $1",
        )
        .bind(operator_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat Destinasi", e))?
        .into_iter()
        .collect();

        let rows: Vec<RouteCandidateRow> = sqlx::query_as(
            "SELECT id, name, destination_ids, extra_cost FROM routes
             WHERE operator_id = $1 AND id <> $2 ORDER BY extra_cost, name, id",
        )
        .bind(operator_id)
        .bind(current_route_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat Rute alternatif", e))?;

        let mut routes = Vec::new();
        for (id, name, dest_ids, extra_cost) in rows {
            let destinations: Vec<Destination> = dest_ids
                .iter()
                .filter_map(|d| {
                    dests.get(d).map(|n| Destination {
                        id: *d,
                        sea_area_name: n.clone(),
                    })
                })
                .collect();

            if destinations.is_empty() || destinations.len() != dest_ids.len() {
                continue;
            }

            let candidate = Trip {
                id: trip_id,
                departure_at,
                vessel_id,
                vessel_type: vessel_type.clone(),
                vessel_max_wave_m,
                destinations,
            };

            if !affected::is_trip_affected(&candidate, warnings, &notices) {
                routes.push(AlternativeRoute {
                    id,
                    name,
                    extra_cost,
                });
            }
        }
        Ok(routes)
    }
}

impl AgentTools {
    async fn list_alternative_routes(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        let trip_id = parse_uuid(args, "trip_id")?;
        let routes = self
            .find_alternative_routes(operator_id, case_id, trip_id)
            .await?;
        let items: Vec<Value> = routes
            .iter()
            .map(|r| json!({"route_id": r.id, "name": r.name, "extra_cost": r.extra_cost}))
            .collect();

        Ok(ToolOutput {
            args_summary: format!("Trip {trip_id}"),
            result_summary: format!("{} Rute alternatif tidak terdampak", items.len()),
            output: json!({"routes": items}),
        })
    }
}

struct ParsedOption {
    kind: &'static str,
    new_departure_at: Option<DateTime<Utc>>,
    new_vessel_id: Option<Uuid>,
    new_route_id: Option<Uuid>,
}

fn parse_uuid(obj: &Value, key: &str) -> Result<Uuid, String> {
    let raw = obj
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{key} wajib diisi"))?;
    Uuid::parse_str(raw).map_err(|_| format!("{key} bukan UUID valid"))
}

fn parse_option(obj: &Value) -> Result<ParsedOption, String> {
    let base = ParsedOption {
        kind: "cancel",
        new_departure_at: None,
        new_vessel_id: None,
        new_route_id: None,
    };

    match obj.get("kind").and_then(Value::as_str) {
        Some("postpone") => {
            let raw = obj
                .get("new_departure_at")
                .and_then(Value::as_str)
                .ok_or("new_departure_at wajib")?;
            let dt =
                DateTime::parse_from_rfc3339(raw).map_err(|_| "new_departure_at bukan ISO 8601")?;

            Ok(ParsedOption {
                kind: "postpone",
                new_departure_at: Some(dt.with_timezone(&Utc)),
                ..base
            })
        }

        Some("swap_vessel") => Ok(ParsedOption {
            kind: "swap_vessel",
            new_vessel_id: Some(parse_uuid(obj, "new_vessel_id")?),
            ..base
        }),

        Some("reroute") => Ok(ParsedOption {
            kind: "reroute",
            new_route_id: Some(parse_uuid(obj, "new_route_id")?),
            ..base
        }),

        Some("cancel") => Ok(base),

        _ => Err("kind harus postpone, swap_vessel, reroute, atau cancel".into()),
    }
}

fn scenario_json(s: &CashScenario) -> Value {
    json!({"held": s.held, "out": s.outflow, "vendor_lost": s.vendor_forfeited})
}

fn simulation_json(sim: &CashSimulation) -> Value {
    json!({"all_join": scenario_json(&sim.all_join), "all_refund": scenario_json(&sim.all_refund),
        "mixed": scenario_json(&sim.mixed)})
}

fn choice_str(choice: ParticipantChoice) -> &'static str {
    match choice {
        ParticipantChoice::Join => "join",
        ParticipantChoice::Voucher => "voucher",
        ParticipantChoice::Refund => "refund",
    }
}

impl AgentTools {
    async fn resolve_option_kind(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        trip_id: Uuid,
        opt: &ParsedOption,
    ) -> Result<TripOptionKind, String> {
        let in_case: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM case_trips WHERE operator_id = $1 AND case_id = $2 AND trip_id = $3 AND active)",
        ).bind(operator_id).bind(case_id).bind(trip_id).fetch_one(&self.pool).await
        .map_err(|e| db_err("cek Trip di kasus",e))?;

        if !in_case {
            return Err("Trip tidak ditemukan dalam kasus aktif ini".into());
        }

        match opt.kind {
            "postpone" => {
                let new_departure_at = opt.new_departure_at.ok_or("new_departure_at wajib")?;
                if new_departure_at < self.now {
                    return Err("waktu keberangkatan tunda sudah lewat".into());
                }
                let target_date = wib_date(new_departure_at);
                let trip = self.load_active_trip(operator_id, case_id, trip_id).await?;
                let (db_warnings, notices) = self.load_trigger_inputs(operator_id, case_id).await?;
                let warnings = db_warnings.as_deref().unwrap_or(&self.simulated_warnings);

                let has_window = reschedule::find_weather_windows(
                    &trip,
                    warnings,
                    &notices,
                    reschedule::MAX_SEARCH_DAYS,
                    self.now,
                )
                .map_err(|e| format!("gagal cek weather window: {e:?}"))?
                .into_iter()
                .any(|w| w.date == target_date);
                if !has_window {
                    return Err("tanggal tunda tidak ada di weather window yang tersedia".into());
                }

                let postponed = Trip {
                    departure_at: new_departure_at,
                    ..trip
                };
                if affected::is_trip_affected(&postponed, warnings, &notices) {
                    return Err("waktu keberangkatan tunda masih terdampak Pemicu".into());
                }

                let min_capacity = self.count_trip_participants(operator_id, trip_id).await?;
                if !self
                    .trip_vessel_is_free(operator_id, &postponed, warnings, min_capacity)
                    .await?
                {
                    return Err("Kapal Trip tidak kosong pada tanggal tunda".into());
                }

                Ok(TripOptionKind::Postpone {
                    new_date: target_date,
                })
            }

            "swap_vessel" => {
                let vid = opt.new_vessel_id.ok_or("new_vessel_id wajib")?;
                let trip = self.load_active_trip(operator_id, case_id, trip_id).await?;
                let (db_warnings, notices) = self.load_trigger_inputs(operator_id, case_id).await?;
                let warnings = db_warnings.as_deref().unwrap_or(&self.simulated_warnings);

                let min_wave_m = required_wave_m(&trip, warnings);
                let min_capacity = self.count_trip_participants(operator_id, trip_id).await?;
                let spare = self
                    .find_spare_vessels_for_operator(
                        operator_id,
                        wib_date(trip.departure_at),
                        min_wave_m,
                        min_capacity,
                    )
                    .await?;
                let chosen = spare
                    .into_iter()
                    .find(|v| v.vessel_id == vid)
                    .ok_or("Kapal pengganti tidak tersedia atau tidak memenuhi syarat")?;

                let vessel_type: String = sqlx::query_scalar(
                    "SELECT vessel_type FROM vessels WHERE operator_id = $1 AND id = $2",
                )
                .bind(operator_id)
                .bind(vid)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| db_err("muat jenis Kapal pengganti", e))?;

                let swapped = Trip {
                    vessel_id: vid,
                    vessel_type,
                    vessel_max_wave_m: chosen.max_wave_m,
                    ..trip
                };
                if affected::is_trip_affected(&swapped, warnings, &notices) {
                    return Err("Kapal pengganti tetap terdampak Pemicu".into());
                }

                Ok(TripOptionKind::SwapVessel)
            }

            "reroute" => {
                let rid = opt.new_route_id.ok_or("new_route_id wajib")?;
                let route = self
                    .find_alternative_routes(operator_id, case_id, trip_id)
                    .await?
                    .into_iter()
                    .find(|r| r.id == rid)
                    .ok_or("Rute pengganti tidak tersedia atau ikut terdampak")?;

                Ok(TripOptionKind::Reroute {
                    extra_cost: route.extra_cost,
                })
            }

            _ => Ok(TripOptionKind::Cancel),
        }
    }
}

impl AgentTools {
    async fn compute_option_cash(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        trip_id: Uuid,
        opt: &ParsedOption,
    ) -> Result<(CashSimulation, Vec<Value>), String> {
        let kind = self
            .resolve_option_kind(operator_id, case_id, trip_id, opt)
            .await?;

        let (refund_pct, voucher_pct, cancel_default): (i32, i32, String) = sqlx::query_as(
            "SELECT weather_refund_pct, voucher_value_pct, cancel_default_choice
             FROM cancellation_policies WHERE operator_id = $1",
        )
        .bind(operator_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err("muat Kebijakan Pembatalan", e))?
        .ok_or("Kebijakan Pembatalan Operator tidak ditemukan")?;

        let policy = CancellationPolicy {
            weather_refund_pct: u32::try_from(refund_pct)
                .map_err(|_| "weather_refund_pct negatif")?,
            voucher_value_pct: u32::try_from(voucher_pct)
                .map_err(|_| "voucher_value_pct negatif")?,
            cancel_default_choice: match cancel_default.as_str() {
                "voucher" => ParticipantChoice::Voucher,
                "refund" => ParticipantChoice::Refund,
                _ => return Err("cancel_default_choice tidak valid".into()),
            },
        };

        let p_rows: Vec<(Uuid, i64, Option<NaiveDate>)> = sqlx::query_as(
            "SELECT id, amount_paid, return_date FROM participants
             WHERE operator_id = $1 AND trip_id = $2 ORDER BY name, id",
        )
        .bind(operator_id)
        .bind(trip_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat Peserta", e))?;

        let v_rows: Vec<(i64, bool)> = sqlx::query_as(
            "SELECT amount, refundable FROM vendor_costs WHERE operator_id = $1 AND trip_id = $2",
        )
        .bind(operator_id)
        .bind(trip_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat Biaya Vendor", e))?;

        let participants: Vec<Participant> = p_rows
            .iter()
            .map(|&(_, amount_paid, return_date)| Participant {
                amount_paid,
                return_date,
            })
            .collect();

        let vendor_costs: Vec<VendorCost> = v_rows
            .into_iter()
            .map(|(amount, refundable)| VendorCost { amount, refundable })
            .collect();

        let sim = cash::simulate_cash(kind, &participants, &vendor_costs, &policy)
            .map_err(|e| format!("gagal hitung Simulasi Kas: {e:?}"))?;

        let mut per_participant = Vec::with_capacity(p_rows.len());
        for (id, amount_paid, return_date) in p_rows {
            let choices: Vec<&str> = cash::allowed_choices(kind, return_date)
                .into_iter()
                .map(choice_str)
                .collect();

            let refund = cash::refund_amount(amount_paid, &policy)
                .map_err(|e| format!("gagal hitung refund: {e:?}"))?;

            let voucher = cash::voucher_value(amount_paid, &policy)
                .map_err(|e| format!("gagal hitung voucher: {e:?}"))?;
            per_participant.push(json!({"participant_id": id, "allowed_choices": choices, "refund_amount": refund, "voucher_amount": voucher}));
        }
        Ok((sim, per_participant))
    }
}

impl AgentTools {
    async fn simulate_cash(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        let trip_id = parse_uuid(args, "trip_id")?;
        let opt_val = args
            .get("option")
            .filter(|v| v.is_object())
            .ok_or("option wajib objek")?;
        let opt = parse_option(opt_val)?;
        let (sim, per_participant) = self
            .compute_option_cash(operator_id, case_id, trip_id, &opt)
            .await?;

        let mut output = simulation_json(&sim);
        output["per_participant"] = json!(per_participant);
        Ok(ToolOutput {
            output,
            args_summary: format!("Trip {trip_id}, opsi {}", opt.kind),
            result_summary: format!(
                "campuran: tertahan Rp{}, keluar Rp{}, vendor hangus Rp{}",
                sim.mixed.held, sim.mixed.outflow, sim.mixed.vendor_forfeited
            ),
        })
    }
}

type PreparedOption = (Uuid, ParsedOption, Value, String);

impl AgentTools {
    async fn prepare_draft_options(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        args: &Value,
    ) -> Result<Vec<PreparedOption>, String> {
        let items = args
            .get("options")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
            .ok_or("options wajib array tidak kosong")?;

        let active_trips: HashSet<Uuid> = sqlx::query_scalar(
            "SELECT trip_id FROM case_trips WHERE operator_id = $1 AND case_id = $2 AND active",
        )
        .bind(operator_id)
        .bind(case_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err("muat Trip aktif kasus", e))?
        .into_iter()
        .collect();

        let mut prepared = Vec::with_capacity(items.len());
        let mut covered = HashSet::new();
        for item in items {
            let trip_id = parse_uuid(item, "trip_id")?;
            let opt = parse_option(item)?;
            let summary = item
                .get("summary")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or("summary wajib diisi")?;
            let (sim, _) = self
                .compute_option_cash(operator_id, case_id, trip_id, &opt)
                .await?;
            covered.insert(trip_id);
            prepared.push((trip_id, opt, simulation_json(&sim), summary.to_string()));
        }
        if covered != active_trips {
            return Err("setiap Trip aktif di Kasus wajib memiliki minimal satu Opsi Trip".into());
        }
        Ok(prepared)
    }
}

impl AgentTools {
    async fn submit_for_approval(
        &self,
        operator_id: Uuid,
        case_id: Uuid,
        args: &Value,
    ) -> Result<ToolOutput, String> {
        let prepared = self
            .prepare_draft_options(operator_id, case_id, args)
            .await?;

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| db_err("mulai transaksi", e))?;
        let status: String = sqlx::query_scalar(
            "SELECT status FROM cases WHERE operator_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(operator_id)
        .bind(case_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err("cek status Kasus", e))?
        .ok_or("Kasus tidak ditemukan")?;

        if !matches!(status.as_str(), "draft" | "rejected") {
            return Err(format!(
                "Kasus berstatus {status}, tidak bisa menyimpan draf"
            ));
        }

        sqlx::query(
            "UPDATE case_trips SET decision_option_id = NULL, decided_by = NULL,
            decided_at = NULL WHERE operator_id = $1 AND case_id = $2",
        )
        .bind(operator_id)
        .bind(case_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err("reset keputusan draf", e))?;

        sqlx::query("DELETE FROM trip_options WHERE operator_id = $1 AND case_id = $2")
            .bind(operator_id)
            .bind(case_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("hapus opsi lama", e))?;

        let mut option_ids = Vec::with_capacity(prepared.len());
        for (trip_id, opt, sim_json, summary) in prepared {
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO trip_options (operator_id, case_id, trip_id, kind, new_departure_at, new_vessel_id,
                 new_route_id, cash_simulation, summary) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id"
            )
            .bind(operator_id).bind(case_id).bind(trip_id).bind(opt.kind).bind(opt.new_departure_at)
            .bind(opt.new_vessel_id).bind(opt.new_route_id).bind(sim_json).bind(summary)
            .fetch_one(&mut *tx).await.map_err(|e| db_err("simpan Opsi Trip", e))?;

            option_ids.push(id);
        }

        sqlx::query("UPDATE cases SET status = 'draft' WHERE operator_id = $1 AND id = $2")
            .bind(operator_id)
            .bind(case_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err("perbarui status Kasus", e))?;

        tx.commit()
            .await
            .map_err(|e| db_err("commit draf Kasus", e))?;

        Ok(ToolOutput {
            result_summary: format!("{} Opsi Trip tersimpan (status: draft)", option_ids.len()),
            args_summary: format!("{} Opsi Trip", option_ids.len()),
            output: json!({"case_status": "draft", "option_ids": option_ids}),
        })
    }
}
