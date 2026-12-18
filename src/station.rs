/// WGS84 ellipsoid constants.
const A_KM: f64 = 6378.137;
const F: f64 = 1.0 / 298.257_223_563;

/// A ground station on the WGS84 ellipsoid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Station {
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub altitude_km: f64,
}

impl Station {
    /// Earth-centred, Earth-fixed position in kilometres.
    pub fn ecef_km(&self) -> [f64; 3] {
        let lat = self.latitude_deg.to_radians();
        let lon = self.longitude_deg.to_radians();
        let e2 = F * (2.0 - F);
        let sin_lat = lat.sin();
        let n = A_KM / (1.0 - e2 * sin_lat * sin_lat).sqrt();
        let h = self.altitude_km;
        [
            (n + h) * lat.cos() * lon.cos(),
            (n + h) * lat.cos() * lon.sin(),
            (n * (1.0 - e2) + h) * sin_lat,
        ]
    }
}

/// Parses "lat,lon,alt_m" as used on the command line, for example "59.33,18.07,30".
pub fn parse(text: &str) -> Result<Station, String> {
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return Err("expected LAT,LON,ALT_M".to_string());
    }
    let latitude_deg: f64 = parts[0].parse().map_err(|_| "bad latitude".to_string())?;
    let longitude_deg: f64 = parts[1].parse().map_err(|_| "bad longitude".to_string())?;
    let altitude_m: f64 = parts[2].parse().map_err(|_| "bad altitude".to_string())?;
    if !altitude_m.is_finite() {
        return Err("altitude must be a finite number".to_string());
    }
    if !(-90.0..=90.0).contains(&latitude_deg) {
        return Err("latitude must be between -90 and 90".to_string());
    }
    if !(-180.0..=180.0).contains(&longitude_deg) {
        return Err("longitude must be between -180 and 180".to_string());
    }
    Ok(Station {
        latitude_deg,
        longitude_deg,
        altitude_km: altitude_m / 1000.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(p: [f64; 3]) -> f64 {
        (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
    }

    #[test]
    fn equator_prime_meridian_is_on_x_axis() {
        let s = Station { latitude_deg: 0.0, longitude_deg: 0.0, altitude_km: 0.0 };
        let p = s.ecef_km();
        assert!((p[0] - A_KM).abs() < 1e-6);
        assert!(p[1].abs() < 1e-6 && p[2].abs() < 1e-6);
    }

    #[test]
    fn north_pole_is_on_z_axis_at_polar_radius() {
        let s = Station { latitude_deg: 90.0, longitude_deg: 0.0, altitude_km: 0.0 };
        let p = s.ecef_km();
        let polar = A_KM * (1.0 - F);
        assert!((p[2] - polar).abs() < 1e-6);
        assert!(p[0].abs() < 1e-6 && p[1].abs() < 1e-6);
    }

    #[test]
    fn altitude_adds_to_radius() {
        let ground = Station { latitude_deg: 0.0, longitude_deg: 90.0, altitude_km: 0.0 };
        let high = Station { altitude_km: 1.0, ..ground };
        assert!((norm(high.ecef_km()) - norm(ground.ecef_km()) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn parses_valid_input() {
        let s = parse("59.33, 18.07, 30").expect("valid");
        assert_eq!(s.latitude_deg, 59.33);
        assert_eq!(s.longitude_deg, 18.07);
        assert!((s.altitude_km - 0.03).abs() < 1e-12);
    }

    #[test]
    fn rejects_non_finite_altitude() {
        assert!(parse("59.33,18.07,nan").is_err());
        assert!(parse("59.33,18.07,inf").is_err());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse("59.33,18.07").is_err());
        assert!(parse("95,0,0").is_err());
        assert!(parse("0,200,0").is_err());
        assert!(parse("a,b,c").is_err());
    }
}
