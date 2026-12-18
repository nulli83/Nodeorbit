use crate::station::Station;
use sgp4::chrono::{Duration, NaiveDateTime};
use sgp4::{Constants, Elements};

/// A satellite ready to propagate: its elements and the built propagator.
pub struct Satellite {
    elements: Elements,
    constants: Constants,
}

/// One pass of a satellite over a station, with times sampled at the search step.
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub rise: NaiveDateTime,
    pub set: NaiveDateTime,
    pub max_elevation_deg: f64,
    pub max_time: NaiveDateTime,
}

/// Look angles from a station to a satellite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub elevation_deg: f64,
    pub range_km: f64,
}

impl Satellite {
    pub fn new(name: &str, line1: &str, line2: &str) -> Result<Self, String> {
        let elements = Elements::from_tle(Some(name.to_string()), line1.as_bytes(), line2.as_bytes())
            .map_err(|e| format!("cannot read elements: {e}"))?;
        let constants = Constants::from_elements(&elements)
            .map_err(|e| format!("cannot build propagator: {e}"))?;
        Ok(Satellite {
            elements,
            constants,
        })
    }

    /// Earth-fixed position in kilometres at the given UTC time.
    pub fn ecef_km(&self, t: NaiveDateTime) -> Result<[f64; 3], String> {
        let minutes = self
            .elements
            .datetime_to_minutes_since_epoch(&t)
            .map_err(|e| format!("time out of range: {e}"))?;
        let prediction = self
            .constants
            .propagate(minutes)
            .map_err(|e| format!("cannot propagate: {e}"))?;
        Ok(teme_to_ecef(prediction.position, gmst_deg(t)))
    }
}

/// Greenwich mean sidereal time in degrees, from the IAU 1982 formula.
/// Accurate to well under a second of time, which is plenty for pass times.
pub fn gmst_deg(t: NaiveDateTime) -> f64 {
    let j2000 = NaiveDateTime::parse_from_str("2000-01-01 12:00:00", "%Y-%m-%d %H:%M:%S")
        .expect("constant date");
    let days = (t - j2000).num_milliseconds() as f64 / 86_400_000.0;
    (280.460_618_37 + 360.985_647_366_29 * days).rem_euclid(360.0)
}

/// Rotates a position from the TEME frame to Earth-fixed coordinates.
pub fn teme_to_ecef(p: [f64; 3], gmst_degrees: f64) -> [f64; 3] {
    let theta = gmst_degrees.to_radians();
    let (s, c) = theta.sin_cos();
    [p[0] * c + p[1] * s, -p[0] * s + p[1] * c, p[2]]
}

/// Elevation above the local horizon and slant range from a station.
pub fn look(station: &Station, sat_ecef: [f64; 3]) -> Look {
    let lat = station.latitude_deg.to_radians();
    let lon = station.longitude_deg.to_radians();
    let s = station.ecef_km();
    let d = [sat_ecef[0] - s[0], sat_ecef[1] - s[1], sat_ecef[2] - s[2]];

    // Topocentric east, north, up components.
    let east = -lon.sin() * d[0] + lon.cos() * d[1];
    let north = -lat.sin() * lon.cos() * d[0] - lat.sin() * lon.sin() * d[1] + lat.cos() * d[2];
    let up = lat.cos() * lon.cos() * d[0] + lat.cos() * lon.sin() * d[1] + lat.sin() * d[2];

    let horizontal = (east * east + north * north).sqrt();
    Look {
        elevation_deg: up.atan2(horizontal).to_degrees(),
        range_km: (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(),
    }
}

/// Elevation of the satellite at `t` relative to `min_elevation_deg`.
fn above(sat: &Satellite, station: &Station, t: NaiveDateTime, min_elevation_deg: f64) -> Result<(bool, f64), String> {
    let look = look(station, sat.ecef_km(t)?);
    Ok((look.elevation_deg >= min_elevation_deg, look.elevation_deg))
}

/// Narrows the moment of a rise or set between `lo` and `hi` down to about one
/// second. `lo` and `hi` must disagree on visibility.
fn refine(
    sat: &Satellite,
    station: &Station,
    mut lo: NaiveDateTime,
    mut hi: NaiveDateTime,
    min_elevation_deg: f64,
) -> Result<NaiveDateTime, String> {
    let lo_visible = above(sat, station, lo, min_elevation_deg)?.0;
    while (hi - lo) > Duration::seconds(1) {
        let mid = lo + (hi - lo) / 2;
        if above(sat, station, mid, min_elevation_deg)?.0 == lo_visible {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(if lo_visible { lo } else { hi })
}

/// Finds passes above `min_elevation_deg` between `start` and `end`. The
/// window is sampled every `step_seconds`, and each rise and set is then
/// refined to about one second. The peak is the highest sampled point.
pub fn find_passes(
    sat: &Satellite,
    station: &Station,
    start: NaiveDateTime,
    end: NaiveDateTime,
    step_seconds: i64,
    min_elevation_deg: f64,
) -> Result<Vec<Pass>, String> {
    if step_seconds <= 0 {
        return Err("step must be positive".to_string());
    }
    let step = Duration::seconds(step_seconds);
    let mut passes: Vec<Pass> = Vec::new();
    let mut current: Option<Pass> = None;

    let mut prev = start;
    let (mut prev_visible, start_elevation) = above(sat, station, start, min_elevation_deg)?;
    if prev_visible {
        current = Some(Pass {
            rise: start,
            set: start,
            max_elevation_deg: start_elevation,
            max_time: start,
        });
    }

    let mut t = start + step;
    while t <= end {
        let (visible, elevation) = above(sat, station, t, min_elevation_deg)?;
        if visible != prev_visible {
            if visible {
                current = Some(Pass {
                    rise: refine(sat, station, prev, t, min_elevation_deg)?,
                    set: t,
                    max_elevation_deg: elevation,
                    max_time: t,
                });
            } else if let Some(mut pass) = current.take() {
                pass.set = refine(sat, station, prev, t, min_elevation_deg)?;
                passes.push(pass);
            }
        }
        if visible {
            if let Some(pass) = current.as_mut() {
                pass.set = t;
                if elevation > pass.max_elevation_deg {
                    pass.max_elevation_deg = elevation;
                    pass.max_time = t;
                }
            }
        }
        prev = t;
        prev_visible = visible;
        t += step;
    }
    if let Some(pass) = current {
        passes.push(pass);
    }
    Ok(passes)
}

/// Speed of light in km/s.
pub const C_KM_S: f64 = 299_792.458;

/// Rate of change of the slant range, in km/s. Positive means receding.
/// Uses a one-second central difference in the Earth-fixed frame, so the
/// station's own rotation is included.
pub fn range_rate_km_s(sat: &Satellite, station: &Station, t: NaiveDateTime) -> Result<f64, String> {
    let before = look(station, sat.ecef_km(t - Duration::seconds(1))?).range_km;
    let after = look(station, sat.ecef_km(t + Duration::seconds(1))?).range_km;
    Ok((after - before) / 2.0)
}

/// Received frequency shift in hertz for a transmitter at `freq_hz` whose
/// range changes at `range_rate_km_s`. Negative when the satellite recedes.
pub fn doppler_shift_hz(freq_hz: f64, range_rate_km_s: f64) -> f64 {
    -freq_hz * range_rate_km_s / C_KM_S
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "ISS (ZARYA)";
    const L1: &str = "1 25544U 98067A   08264.51782528 -.00002182  00000-0 -11606-4 0  2927";
    const L2: &str = "2 25544  51.6416 247.4627 0006703 130.5360 325.0288 15.72125391563537";

    fn station() -> Station {
        Station { latitude_deg: 59.33, longitude_deg: 18.07, altitude_km: 0.03 }
    }

    #[test]
    fn gmst_at_j2000_noon_matches_constant() {
        let t = NaiveDateTime::parse_from_str("2000-01-01 12:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
        assert!((gmst_deg(t) - 280.460_618_37).abs() < 1e-6);
    }

    #[test]
    fn teme_rotation_keeps_length() {
        let p = [4000.0, -1000.0, 5000.0];
        let e = teme_to_ecef(p, 123.4);
        let norm = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        assert!((norm(p) - norm(e)).abs() < 1e-9);
        assert!((p[2] - e[2]).abs() < 1e-12);
    }

    #[test]
    fn satellite_straight_overhead_is_at_zenith() {
        let s = Station { latitude_deg: 0.0, longitude_deg: 0.0, altitude_km: 0.0 };
        let p = s.ecef_km();
        let look = look(&s, [p[0] + 400.0, p[1], p[2]]);
        assert!((look.elevation_deg - 90.0).abs() < 1e-9);
        assert!((look.range_km - 400.0).abs() < 1e-9);
    }

    #[test]
    fn satellite_on_horizon_has_zero_elevation() {
        let s = Station { latitude_deg: 0.0, longitude_deg: 0.0, altitude_km: 0.0 };
        let p = s.ecef_km();
        let look = look(&s, [p[0], p[1], p[2] + 400.0]);
        assert!(look.elevation_deg.abs() < 1e-9);
    }

    #[test]
    fn iss_has_passes_over_a_day() {
        let sat = Satellite::new(NAME, L1, L2).expect("valid");
        let start = sat.elements.datetime;
        let end = start + Duration::hours(24);
        let passes = find_passes(&sat, &station(), start, end, 30, 0.0).expect("search");
        assert!(!passes.is_empty(), "expected at least one pass in a day");
        for p in &passes {
            assert!(p.rise <= p.set);
            assert!(p.max_elevation_deg >= 0.0);
            assert!(p.max_time >= p.rise && p.max_time <= p.set);
        }
    }

    #[test]
    fn doppler_sign_and_size() {
        // 7 km/s receding at 437 MHz lowers the frequency by about 10.2 kHz.
        let shift = doppler_shift_hz(437.0e6, 7.0);
        assert!(shift < 0.0);
        assert!((shift + 10_205.0).abs() < 10.0);
        assert!(doppler_shift_hz(437.0e6, -7.0) > 0.0);
    }

    #[test]
    fn iss_shift_goes_from_positive_to_negative_over_a_pass() {
        let sat = Satellite::new(NAME, L1, L2).expect("valid");
        let start = sat.elements.datetime;
        let passes = find_passes(&sat, &station(), start, start + Duration::hours(24), 30, 0.0)
            .expect("search");
        let pass = passes.first().expect("a pass in a day");
        let rise = range_rate_km_s(&sat, &station(), pass.rise).expect("rate");
        let set = range_rate_km_s(&sat, &station(), pass.set).expect("rate");
        assert!(rise < 0.0, "approaching at rise means range shrinking");
        assert!(set > 0.0, "receding at set means range growing");
    }

    #[test]
    fn pass_already_in_progress_counts_its_starting_elevation() {
        let sat = Satellite::new(NAME, L1, L2).expect("valid");
        let st = station();
        let mut t = NaiveDateTime::parse_from_str("2008-09-21 17:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
        let mut found = None;
        for _ in 0..60 {
            let (visible, elevation) = above(&sat, &st, t, 0.0).expect("propagates");
            if visible {
                found = Some((t, elevation));
                break;
            }
            t += Duration::seconds(30);
        }
        let (start, start_elevation) = found.expect("ISS is up somewhere in the first 30 minutes");
        let passes = find_passes(&sat, &st, start, start + Duration::minutes(15), 30, 0.0)
            .expect("search");
        let first = passes.first().expect("a pass in progress");
        assert_eq!(first.rise, start);
        assert!(first.max_elevation_deg >= start_elevation);
    }

    #[test]
    fn bad_step_is_rejected() {
        let sat = Satellite::new(NAME, L1, L2).expect("valid");
        let t = sat.elements.datetime;
        assert!(find_passes(&sat, &station(), t, t, 0, 0.0).is_err());
    }
}
