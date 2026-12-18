# nodeorbit

Open-source ground station network. Low-cost receiver designs, open decoding software, and shared satellite data.

## Goal

Make orbital signal reception cheap and open. Anyone can build a station, connect it, and contribute passes.

## Status

Planning. See PLAN.md for the one-year schedule.

## Layout (planned)

    hw/        receiver and antenna designs, BOM, build notes
    sw/        capture, decode, and upload daemon (C and Python)
    net/       ingest server, station registry, pass database
    docs/      build guides and protocol notes

## Build

Not yet. First milestone is a working receiver on one bench.

## License

To be decided before the first release. Hardware: CERN-OHL-S. Software: GPL-3.0.
