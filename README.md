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
    nodeorbit passes FILE --station LAT,LON,ALT_M [--start "YYYY-MM-DD HH:MM:SS"] [--hours 24] [--step 30] [--min-elevation 0]
    nodeorbit doppler FILE --station LAT,LON,ALT_M --freq-mhz F [--start "..."] [--hours 24] [--every 10]

Passes are sampled every 30 seconds by default. Rise and set times are then refined to about one second. `tools/check_skyfield.py` compares the results with an independent calculation (needs `pip install skyfield`). Predictions far from the element epoch get less accurate. Receiver and capture code come later.

## License

To be decided before the first release. Hardware: CERN-OHL-S. Software: GPL-3.0.
