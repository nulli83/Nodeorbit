/// Like println!, but exits quietly when the reader has closed the pipe,
/// for example after `nodeorbit passes ... | head`.
macro_rules! say {
    ($($arg:tt)*) => {{
        use std::io::Write;
        if writeln!(std::io::stdout(), $($arg)*).is_err() {
            std::process::exit(0);
        }
    }};
}

mod orbit;
mod iq;
mod pass;
mod station;
mod tle;

use clap::{Parser, Subcommand};
use std::fs;
use std::process::ExitCode;

const EARTH_RADIUS_KM: f64 = 6371.0;

#[derive(Parser)]
#[command(name = "nodeorbit", version, about = "Ground station network tools")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check a TLE file and list the satellites it contains.
    Tle {
        /// Path to a file with two-line or three-line element sets.
        path: String,
        /// Print only the number of valid and invalid entries.
        #[arg(long)]
        summary: bool,
    },
    /// Check a station location and print its Earth-centred position.
    Station {
        /// LAT,LON,ALT_M, for example 59.33,18.07,30
        location: String,
    },
    /// List passes of each satellite over a station.
    Passes {
        /// Path to a file with element sets.
        path: String,
        /// LAT,LON,ALT_M of the station.
        #[arg(long)]
        station: String,
        /// Start time in UTC, as "YYYY-MM-DD HH:MM:SS". Defaults to now.
        #[arg(long)]
        start: Option<String>,
        /// Length of the search window in hours.
        #[arg(long, default_value_t = 24.0)]
        hours: f64,
        /// Sampling step in seconds.
        #[arg(long, default_value_t = 30)]
        step: i64,
        /// Minimum elevation in degrees.
        #[arg(long, default_value_t = 0.0)]
        min_elevation: f64,
        /// Only satellites whose name contains this text, ignoring case.
        #[arg(long)]
        only: Option<String>,
    },
    /// Print the Doppler shift of each satellite's passes at a given frequency.
    Doppler {
        /// Path to a file with element sets.
        path: String,
        /// LAT,LON,ALT_M of the station.
        #[arg(long)]
        station: String,
        /// Transmit frequency in MHz.
        #[arg(long)]
        freq_mhz: f64,
        /// Start time in UTC, as "YYYY-MM-DD HH:MM:SS". Defaults to now.
        #[arg(long)]
        start: Option<String>,
        /// Length of the search window in hours.
        #[arg(long, default_value_t = 24.0)]
        hours: f64,
        /// Seconds between printed samples.
        #[arg(long, default_value_t = 10)]
        every: i64,
    },
    /// Find the strongest frequency in each block of a recorded IQ file (cf32).
    Iq {
        /// Path to a .cf32 or .fc32 file.
        path: String,
        /// Sample rate in samples per second.
        #[arg(long)]
        rate: f64,
        /// Samples per block. Must be a power of two.
        #[arg(long, default_value_t = 4096)]
        block: usize,
        /// Sample format: cf32 (float pairs) or u8 (rtl_sdr unsigned bytes).
        #[arg(long, default_value = "cf32")]
        format: String,
    },
    /// Print each satellite's position in km, a given number of minutes after its epoch.
    Position {
        /// Path to a file with two-line or three-line element sets.
        path: String,
        /// Minutes after the element epoch.
        #[arg(long, default_value_t = 0.0)]
        minutes: f64,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Tle { path, summary } => run_tle(&path, summary),
        Command::Station { location } => run_station(&location),
        Command::Iq { path, rate, block, format } => run_iq(&path, rate, block, &format),
        Command::Doppler { path, station, freq_mhz, start, hours, every } => {
            run_doppler(&path, &station, freq_mhz, start.as_deref(), hours, every)
        }
        Command::Passes { path, station, start, hours, step, min_elevation, only } => {
            run_passes(&path, &station, start.as_deref(), hours, step, min_elevation, only.as_deref())
        }
        Command::Position { path, minutes } => run_position(&path, minutes),
    }
}

fn run_tle(path: &str, summary: bool) -> ExitCode {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("nodeorbit: cannot read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let results = tle::parse_file(&text);
    let mut ok = 0usize;
    let mut bad = 0usize;

    for result in &results {
        match result {
            Ok(t) => {
                ok += 1;
                if !summary {
                    say!(
                        "{:>6}  {:<24}  epoch {}  incl {:8.4}  ecc {:.7}  n {:.8}",
                        t.catalog,
                        if t.name.is_empty() { "-" } else { &t.name },
                        format_args!("{}:{:012.8}", t.epoch_year, t.epoch_day),
                        t.inclination_deg,
                        t.eccentricity,
                        t.mean_motion_rev_day,
                    );
                }
            }
            Err(e) => {
                bad += 1;
                if !summary {
                    eprintln!("error: {e}");
                }
            }
        }
    }

    say!("valid: {ok}  invalid: {bad}");

    if bad > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn run_position(path: &str, minutes: f64) -> ExitCode {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("nodeorbit: cannot read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut failed = false;
    for result in tle::parse_file(&text) {
        match result {
            Ok(t) => match orbit::position_km(&t.name, &t.line1, &t.line2, minutes) {
                Ok(pos) => {
                    let r = orbit::radius_km(pos);
                    say!(
                        "{:>6}  {:<24}  x {:10.1}  y {:10.1}  z {:10.1}  alt {:8.1} km",
                        t.catalog,
                        if t.name.is_empty() { "-" } else { &t.name },
                        pos[0],
                        pos[1],
                        pos[2],
                        r - EARTH_RADIUS_KM,
                    );
                }
                Err(e) => {
                    failed = true;
                    eprintln!("error: {}: {e}", t.name);
                }
            },
            Err(e) => {
                failed = true;
                eprintln!("error: {e}");
            }
        }
    }

    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn run_station(location: &str) -> ExitCode {
    match station::parse(location) {
        Ok(s) => {
            let p = s.ecef_km();
            say!(
                "lat {:.4}  lon {:.4}  alt {:.3} km  ecef x {:.3}  y {:.3}  z {:.3} km",
                s.latitude_deg, s.longitude_deg, s.altitude_km, p[0], p[1], p[2]
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("nodeorbit: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_passes(
    path: &str,
    station_text: &str,
    start_text: Option<&str>,
    hours: f64,
    step: i64,
    min_elevation: f64,
    only: Option<&str>,
) -> ExitCode {
    let station = match station::parse(station_text) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("nodeorbit: {e}");
            return ExitCode::FAILURE;
        }
    };
    let start = match start_text {
        Some(text) => match sgp4::chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S") {
            Ok(t) => t,
            Err(_) => {
                eprintln!("nodeorbit: start must look like \"YYYY-MM-DD HH:MM:SS\"");
                return ExitCode::FAILURE;
            }
        },
        None => {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            match sgp4::chrono::DateTime::from_timestamp(secs, 0) {
                Some(d) => d.naive_utc(),
                None => {
                    eprintln!("nodeorbit: cannot read the system clock");
                    return ExitCode::FAILURE;
                }
            }
        }
    };

    let end = match window_end(start, hours) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("nodeorbit: {e}");
            return ExitCode::FAILURE;
        }
    };

    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("nodeorbit: cannot read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let wanted = only.map(str::to_lowercase);
    let mut failed = false;
    for result in tle::parse_file(&text) {
        let t = match result {
            Ok(t) => t,
            Err(e) => {
                failed = true;
                eprintln!("error: {e}");
                continue;
            }
        };
        if let Some(w) = &wanted {
            if !t.name.to_lowercase().contains(w) {
                continue;
            }
        }
        let sat = match pass::Satellite::new(&t.name, &t.line1, &t.line2) {
            Ok(s) => s,
            Err(e) => {
                failed = true;
                eprintln!("error: {}: {e}", t.name);
                continue;
            }
        };
        let name = if t.name.is_empty() { "-" } else { &t.name };
        match pass::find_passes(&sat, &station, start, end, step, min_elevation) {
            Ok(passes) => {
                if passes.is_empty() {
                    say!("{:>6}  {:<24}  no passes", t.catalog, name);
                }
                for p in passes {
                    say!(
                        "{:>6}  {:<24}  rise {}  set {}  max {:5.1} deg at {}",
                        t.catalog,
                        name,
                        p.rise.format("%Y-%m-%d %H:%M:%S"),
                        p.set.format("%Y-%m-%d %H:%M:%S"),
                        p.max_elevation_deg,
                        p.max_time.format("%H:%M:%S"),
                    );
                }
            }
            Err(e) => {
                failed = true;
                eprintln!("error: {name}: {e}");
            }
        }
    }

    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn run_doppler(
    path: &str,
    station_text: &str,
    freq_mhz: f64,
    start_text: Option<&str>,
    hours: f64,
    every: i64,
) -> ExitCode {
    let station = match station::parse(station_text) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("nodeorbit: {e}");
            return ExitCode::FAILURE;
        }
    };
    if freq_mhz.is_nan() || freq_mhz <= 0.0 || every <= 0 {
        eprintln!("nodeorbit: frequency and --every must be positive");
        return ExitCode::FAILURE;
    }
    let start = match resolve_start(start_text) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("nodeorbit: {e}");
            return ExitCode::FAILURE;
        }
    };
    let end = match window_end(start, hours) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("nodeorbit: {e}");
            return ExitCode::FAILURE;
        }
    };
    let freq_hz = freq_mhz * 1.0e6;

    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("nodeorbit: cannot read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let mut failed = false;
    for result in tle::parse_file(&text) {
        let t = match result {
            Ok(t) => t,
            Err(e) => {
                failed = true;
                eprintln!("error: {e}");
                continue;
            }
        };
        let sat = match pass::Satellite::new(&t.name, &t.line1, &t.line2) {
            Ok(s) => s,
            Err(e) => {
                failed = true;
                eprintln!("error: {}: {e}", t.name);
                continue;
            }
        };
        let name = if t.name.is_empty() { "-" } else { &t.name };
        let passes = match pass::find_passes(&sat, &station, start, end, 30, 0.0) {
            Ok(p) => p,
            Err(e) => {
                failed = true;
                eprintln!("error: {name}: {e}");
                continue;
            }
        };
        for p in passes {
            let mut when = p.rise;
            while when <= p.set {
                let rate = match pass::range_rate_km_s(&sat, &station, when) {
                    Ok(r) => r,
                    Err(e) => {
                        failed = true;
                        eprintln!("error: {name}: {e}");
                        break;
                    }
                };
                say!(
                    "{:>6}  {:<24}  {}  shift {:+10.1} Hz  rate {:+7.3} km/s",
                    t.catalog,
                    name,
                    when.format("%Y-%m-%d %H:%M:%S"),
                    pass::doppler_shift_hz(freq_hz, rate),
                    rate,
                );
                when += sgp4::chrono::Duration::seconds(every);
            }
        }
    }

    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn resolve_start(text: Option<&str>) -> Result<sgp4::chrono::NaiveDateTime, String> {
    match text {
        Some(text) => sgp4::chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
            .map_err(|_| "start must look like \"YYYY-MM-DD HH:MM:SS\"".to_string()),
        None => {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            sgp4::chrono::DateTime::from_timestamp(secs, 0)
                .map(|d| d.naive_utc())
                .ok_or_else(|| "cannot read the system clock".to_string())
        }
    }
}

fn run_iq(path: &str, rate: f64, block: usize, format: &str) -> ExitCode {
    if rate.is_nan() || rate <= 0.0 {
        eprintln!("nodeorbit: --rate must be positive");
        return ExitCode::FAILURE;
    }
    if block == 0 || !block.is_power_of_two() {
        eprintln!("nodeorbit: --block must be a power of two");
        return ExitCode::FAILURE;
    }
    let format = match iq::Format::parse(format) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("nodeorbit: {e}");
            return ExitCode::FAILURE;
        }
    };
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("nodeorbit: cannot read {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let result = iq::for_each_block(std::io::BufReader::new(file), format, block, |index, samples| {
        let f = iq::peak_frequency_hz(samples, rate)?;
        say!("block {index:6}  peak {f:+12.1} Hz");
        Ok(())
    });
    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nodeorbit: {path}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn window_end(start: sgp4::chrono::NaiveDateTime, hours: f64) -> Result<sgp4::chrono::NaiveDateTime, String> {
    if !hours.is_finite() || hours <= 0.0 {
        return Err("--hours must be a positive number".to_string());
    }
    let seconds = (hours * 3600.0) as i64;
    sgp4::chrono::Duration::try_seconds(seconds)
        .and_then(|d| start.checked_add_signed(d))
        .ok_or_else(|| "--hours is too large".to_string())
}
