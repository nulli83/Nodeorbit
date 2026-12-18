use std::fs;
use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_nodeorbit");

const ISS: &str = "ISS (ZARYA)
1 25544U 98067A   08264.51782528 -.00002182  00000-0 -11606-4 0  2927
2 25544  51.6416 247.4627 0006703 130.5360 325.0288 15.72125391563537
";

fn write_temp(name: &str, contents: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("nodeorbit-tests");
    fs::create_dir_all(&dir).expect("create temp dir");
    let path = dir.join(name);
    fs::write(&path, contents).expect("write temp file");
    path
}

#[test]
fn tle_valid_file_exits_zero() {
    let path = write_temp("valid.tle", ISS);
    let out = Command::new(BIN)
        .args(["tle", path.to_str().unwrap()])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("ISS (ZARYA)"));
    assert!(stdout.contains("valid: 1  invalid: 0"));
}

#[test]
fn tle_summary_prints_only_counts() {
    let path = write_temp("summary.tle", ISS);
    let out = Command::new(BIN)
        .args(["tle", "--summary", path.to_str().unwrap()])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(stdout.trim(), "valid: 1  invalid: 0");
}

#[test]
fn tle_bad_checksum_exits_nonzero() {
    let bad = ISS.replace("2927", "2928");
    let path = write_temp("bad.tle", &bad);
    let out = Command::new(BIN)
        .args(["tle", path.to_str().unwrap()])
        .output()
        .expect("run binary");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("checksum mismatch"));
}

#[test]
fn tle_missing_file_exits_nonzero() {
    let out = Command::new(BIN)
        .args(["tle", "/nonexistent/nodeorbit-missing.tle"])
        .output()
        .expect("run binary");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("cannot read"));
}

#[test]
fn no_arguments_shows_usage_and_fails() {
    let out = Command::new(BIN).output().expect("run binary");
    assert!(!out.status.success());
}

#[test]
fn position_prints_altitude_for_iss() {
    let path = write_temp("position.tle", ISS);
    let out = Command::new(BIN)
        .args(["position", path.to_str().unwrap(), "--minutes", "0"])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("ISS (ZARYA)"));
    assert!(stdout.contains("km"));
}

#[test]
fn station_prints_position() {
    let out = Command::new(BIN)
        .args(["station", "59.33,18.07,30"])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("ecef"));
}

#[test]
fn station_rejects_bad_latitude() {
    let out = Command::new(BIN)
        .args(["station", "95,0,0"])
        .output()
        .expect("run binary");
    assert!(!out.status.success());
}

#[test]
fn passes_lists_iss_passes_for_a_day() {
    let path = write_temp("passes.tle", ISS);
    let out = Command::new(BIN)
        .args([
            "passes",
            path.to_str().unwrap(),
            "--station",
            "59.33,18.07,30",
            "--start",
            "2008-09-21 12:00:00",
            "--hours",
            "24",
        ])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("rise"));
    assert!(stdout.contains("ISS (ZARYA)"));
}

#[test]
fn passes_rejects_bad_start_time() {
    let path = write_temp("passes-bad.tle", ISS);
    let out = Command::new(BIN)
        .args([
            "passes",
            path.to_str().unwrap(),
            "--station",
            "59.33,18.07,30",
            "--start",
            "yesterday",
        ])
        .output()
        .expect("run binary");
    assert!(!out.status.success());
}

#[test]
fn doppler_prints_signed_shift() {
    let path = write_temp("doppler.tle", ISS);
    let out = Command::new(BIN)
        .args([
            "doppler",
            path.to_str().unwrap(),
            "--station",
            "59.33,18.07,30",
            "--freq-mhz",
            "145.8",
            "--start",
            "2008-09-21 17:00:00",
            "--hours",
            "2",
            "--every",
            "60",
        ])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("shift"));
    assert!(stdout.contains("Hz"));
}

#[test]
fn passes_only_filters_by_name() {
    let path = write_temp("only.tle", ISS);
    let out = Command::new(BIN)
        .args([
            "passes",
            path.to_str().unwrap(),
            "--station",
            "59.33,18.07,30",
            "--start",
            "2008-09-21 12:00:00",
            "--hours",
            "24",
            "--only",
            "no-such-satellite",
        ])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty());
}

#[test]
fn iq_reports_tone_frequency() {
    let rate = 48_000.0_f64;
    let mut bytes = Vec::new();
    for i in 0..8192 {
        let phase = 2.0 * std::f64::consts::PI * 1234.5 * i as f64 / rate;
        bytes.extend_from_slice(&(phase.cos() as f32).to_le_bytes());
        bytes.extend_from_slice(&(phase.sin() as f32).to_le_bytes());
    }
    let path = write_temp("tone.cf32", "");
    fs::write(&path, &bytes).expect("write iq");
    let out = Command::new(BIN)
        .args(["iq", path.to_str().unwrap(), "--rate", "48000", "--block", "4096"])
        .output()
        .expect("run binary");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("peak"));
    assert!(stdout.contains("+1230.5 Hz") || stdout.contains("+1242.2 Hz"));
}

#[test]
fn passes_rejects_huge_window_without_panicking() {
    let path = write_temp("huge.tle", ISS);
    let out = Command::new(BIN)
        .args([
            "passes",
            path.to_str().unwrap(),
            "--station",
            "59.33,18.07,30",
            "--start",
            "2008-09-21 12:00:00",
            "--hours",
            "1e15",
        ])
        .output()
        .expect("run binary");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("too large"), "stderr was: {stderr}");
}
