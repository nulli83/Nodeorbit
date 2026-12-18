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

The `tle` command lists satellites in an element file and checks each line. Receiver and capture code come later.

## License

To be decided before the first release. Hardware: CERN-OHL-S. Software: GPL-3.0.
