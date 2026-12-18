use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct Tle {
    pub name: String,
    pub catalog: u32,
    pub epoch_year: u32,
    pub epoch_day: f64,
    pub inclination_deg: f64,
    pub eccentricity: f64,
    pub mean_motion_rev_day: f64,
    pub line1: String,
    pub line2: String,
}

#[derive(Debug, PartialEq)]
pub enum TleError {
    MissingLine,
    BadLength(usize),
    BadPrefix(&'static str),
    Checksum(&'static str),
    Parse(&'static str),
}

impl fmt::Display for TleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TleError::MissingLine => write!(f, "missing TLE line"),
            TleError::BadLength(n) => write!(f, "line has length {n}, expected 69"),
            TleError::BadPrefix(which) => write!(f, "{which} line does not start with its number"),
            TleError::Checksum(which) => write!(f, "{which} line checksum mismatch"),
            TleError::Parse(field) => write!(f, "cannot parse field {field}"),
        }
    }
}

impl std::error::Error for TleError {}

/// Modulo-10 checksum over the first 68 characters. Digits count as their
/// value, a minus sign counts as 1, everything else as 0.
pub fn checksum(line: &str) -> u32 {
    line.chars()
        .take(68)
        .map(|c| match c {
            '0'..='9' => c.to_digit(10).unwrap_or(0),
            '-' => 1,
            _ => 0,
        })
        .sum::<u32>()
        % 10
}

fn field<T: std::str::FromStr>(line: &str, range: std::ops::Range<usize>, name: &'static str) -> Result<T, TleError> {
    line.get(range)
        .map(str::trim)
        .and_then(|s| s.parse::<T>().ok())
        .ok_or(TleError::Parse(name))
}

fn check_line(line: &str, number: char, which: &'static str) -> Result<(), TleError> {
    if line.len() != 69 {
        return Err(TleError::BadLength(line.len()));
    }
    if !line.starts_with(number) {
        return Err(TleError::BadPrefix(which));
    }
    let expected = line
        .chars()
        .nth(68)
        .and_then(|c| c.to_digit(10))
        .ok_or(TleError::Checksum(which))?;
    if checksum(line) != expected {
        return Err(TleError::Checksum(which));
    }
    Ok(())
}

/// Parses one three-line element set. `name` is the first line, trimmed.
pub fn parse(name: &str, line1: &str, line2: &str) -> Result<Tle, TleError> {
    check_line(line1, '1', "first")?;
    check_line(line2, '2', "second")?;

    let catalog: u32 = field(line1, 2..7, "catalog")?;
    let yy: u32 = field(line1, 18..20, "epoch year")?;
    let epoch_day: f64 = field(line1, 20..32, "epoch day")?;

    // Two-digit years: 57-99 are 1957-1999, 00-56 are 2000-2056.
    let epoch_year = if yy < 57 { 2000 + yy } else { 1900 + yy };

    let inclination_deg: f64 = field(line2, 8..16, "inclination")?;
    let eccentricity: f64 = field(line2, 26..33, "eccentricity")
        .map(|v: f64| v / 1e7)?;
    let mean_motion_rev_day: f64 = field(line2, 52..63, "mean motion")?;

    Ok(Tle {
        name: name.trim().to_string(),
        catalog,
        epoch_year,
        epoch_day,
        inclination_deg,
        eccentricity,
        mean_motion_rev_day,
        line1: line1.to_string(),
        line2: line2.to_string(),
    })
}

/// Reads a file of TLEs in either two-line or three-line (named) form.
pub fn parse_file(text: &str) -> Vec<Result<Tle, TleError>> {
    let lines: Vec<&str> = text.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].starts_with("1 ") {
            // Two-line form, no name.
            match (lines.get(i), lines.get(i + 1)) {
                (Some(l1), Some(l2)) => out.push(parse("", l1, l2)),
                _ => out.push(Err(TleError::MissingLine)),
            }
            i += 2;
        } else {
            // Three-line form: name, then the two element lines.
            match (lines.get(i + 1), lines.get(i + 2)) {
                (Some(l1), Some(l2)) => out.push(parse(lines[i], l1, l2)),
                _ => out.push(Err(TleError::MissingLine)),
            }
            i += 3;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // ISS (ZARYA), published example element set.
    const NAME: &str = "ISS (ZARYA)";
    const L1: &str = "1 25544U 98067A   08264.51782528 -.00002182  00000-0 -11606-4 0  2927";
    const L2: &str = "2 25544  51.6416 247.4627 0006703 130.5360 325.0288 15.72125391563537";

    #[test]
    fn checksum_matches_published_lines() {
        assert_eq!(checksum(L1), 7);
        assert_eq!(checksum(L2), 7);
    }

    #[test]
    fn parses_iss() {
        let tle = parse(NAME, L1, L2).expect("valid TLE");
        assert_eq!(tle.name, "ISS (ZARYA)");
        assert_eq!(tle.catalog, 25544);
        assert_eq!(tle.epoch_year, 2008);
        assert!((tle.epoch_day - 264.51782528).abs() < 1e-8);
        assert!((tle.inclination_deg - 51.6416).abs() < 1e-6);
        assert!((tle.eccentricity - 0.0006703).abs() < 1e-9);
        assert!((tle.mean_motion_rev_day - 15.72125391).abs() < 1e-7);
    }

    #[test]
    fn rejects_bad_checksum() {
        let bad = L1.replace("2927", "2928");
        assert_eq!(parse(NAME, &bad, L2), Err(TleError::Checksum("first")));
    }

    #[test]
    fn rejects_short_line() {
        assert_eq!(parse(NAME, &L1[..60], L2), Err(TleError::BadLength(60)));
    }

    #[test]
    fn parses_file_with_names() {
        let text = format!("{NAME}\n{L1}\n{L2}\n");
        let results = parse_file(&text);
        assert_eq!(results.len(), 1);
        assert!(results[0].is_ok());
    }

    #[test]
    fn parses_file_without_names() {
        let text = format!("{L1}\n{L2}\n");
        let results = parse_file(&text);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].as_ref().unwrap().name, "");
    }
}
