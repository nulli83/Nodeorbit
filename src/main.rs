mod tle;

use clap::{Parser, Subcommand};
use std::fs;
use std::process::ExitCode;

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
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Tle { path, summary } => run_tle(&path, summary),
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
