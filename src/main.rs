mod orbit;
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
                    println!(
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

    println!("valid: {ok}  invalid: {bad}");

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
                    println!(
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
            println!(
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
