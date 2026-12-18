# nodeorbit

Open-source ground station network. Low-cost receiver designs, open decoding software, and shared satellite data.

## Goal

Make orbital signal reception cheap and open. Anyone can build a station, connect it, and contribute passes.

## Status

Planning. See PLAN.md for the one-year schedule.

## Layout (planned)

    hw/        receiver and antenna designs, BOM, build notes
    sw/        capture, decode, and upload daemon (Rust)
    net/       ingest server, station registry, pass database
    docs/      build guides and protocol notes

## Build

    cargo build --release
    cargo test
    ./target/release/nodeorbit tle path/to/elements.tle

Commands:

    nodeorbit tle FILE [--summary]              list and check element sets
    nodeorbit station LAT,LON,ALT_M             print a station position
    nodeorbit position FILE [--minutes N]       satellite positions in km
    nodeorbit passes FILE --station LAT,LON,ALT_M [--start "YYYY-MM-DD HH:MM:SS"] [--hours 24] [--step 30] [--min-elevation 0] [--only NAME]
    nodeorbit doppler FILE --station LAT,LON,ALT_M --freq-mhz F [--start "..."] [--hours 24] [--every 10]
    nodeorbit iq RECORDING --rate HZ [--block 4096] [--format cf32|u8]     peak frequency per block

Passes are sampled every 30 seconds by default. Rise and set times are then refined to about one second. `tools/check_skyfield.py` compares the results with an independent calculation (needs `pip install skyfield`). Predictions far from the element epoch get less accurate. Receiver and capture code come later.

## Validation

Checked against skyfield on the ISS, 18 Dec 2026, station 59.33,18.07,30 m, elevation 10 degrees:

- Rise and set times agree to within about one second on all six events.
- Range rate agrees to about 0.02 km/s. At 145.8 MHz that is roughly 10 Hz of Doppler shift. The gap is probably a frame difference between the two libraries, but that is not confirmed.

## License

To be decided before the first release. Hardware: CERN-OHL-S. Software: GPL-3.0.
