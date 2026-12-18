use sgp4::{Constants, Elements, MinutesSinceEpoch};

/// Position of a satellite in the TEME frame, in kilometres, at `minutes`
/// after the TLE epoch.
pub fn position_km(
    name: &str,
    line1: &str,
    line2: &str,
    minutes: f64,
) -> Result<[f64; 3], String> {
    let elements = Elements::from_tle(Some(name.to_string()), line1.as_bytes(), line2.as_bytes())
        .map_err(|e| format!("cannot read elements: {e}"))?;
    let constants = Constants::from_elements(&elements)
        .map_err(|e| format!("cannot build propagator: {e}"))?;
    let prediction = constants
        .propagate(MinutesSinceEpoch(minutes))
        .map_err(|e| format!("cannot propagate: {e}"))?;
    Ok(prediction.position)
}

/// Distance from the centre of the Earth, in kilometres.
pub fn radius_km(position: [f64; 3]) -> f64 {
    (position[0] * position[0] + position[1] * position[1] + position[2] * position[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "ISS (ZARYA)";
    const L1: &str = "1 25544U 98067A   08264.51782528 -.00002182  00000-0 -11606-4 0  2927";
    const L2: &str = "2 25544  51.6416 247.4627 0006703 130.5360 325.0288 15.72125391563537";

    #[test]
    fn iss_is_in_low_earth_orbit_at_epoch() {
        let pos = position_km(NAME, L1, L2, 0.0).expect("propagates");
        let r = radius_km(pos);
        // Earth radius is about 6371 km; the ISS flies roughly 330 to 430 km up.
        assert!(r > 6600.0 && r < 6850.0, "radius {r} km out of range");
    }

    #[test]
    fn position_changes_over_time() {
        let a = position_km(NAME, L1, L2, 0.0).expect("propagates");
        let b = position_km(NAME, L1, L2, 10.0).expect("propagates");
        assert_ne!(a, b);
    }

    #[test]
    fn bad_elements_return_error() {
        let bad = "1 garbage";
        assert!(position_km(NAME, bad, L2, 0.0).is_err());
    }
}
