# PLAN

One year. Each month ends with something that runs or can be checked.

## Months 1-2: Scope and bench receiver

- Pick the first target: amateur-band satellites with public telemetry (APRS, LoRa beacons, CW).
- Choose an SDR (RTL-SDR v4 for the first prototype).
- Build a fixed-point antenna mount, record the first passes.
- Done when: a recorded pass of a known satellite decodes offline.

## Months 3-4: Capture and decode software

- Capture daemon in Rust: tune, record IQ, timestamp to GPS or NTP.
- Rust decoder for the first protocol.
- Pass predictor from published TLEs (SGP4).
- Done when: the daemon records a full pass unattended and the decoder outputs the telemetry frames.

## Months 5-6: Antenna and front end

- Design a low-noise amplifier and filter for 137 MHz and 435 MHz.
- Measure the pattern and gain on a rooftop or open field.
- Write the BOM and a build guide that a stranger can follow.
- Done when: a second builder reproduces the station from the docs alone.

## Months 7-8: Ingest server

- Station registration and authentication (token per station).
- Upload of pass metadata and decoded frames.
- Store in PostgreSQL. Query by satellite and time.
- Done when: three stations upload the same pass and the server deduplicates it.

## Months 9-10: Second station and coverage

- Build two more stations at different sites.
- Measure coverage gaps and tune the predictor.
- Publish a coverage map from real data.
- Done when: the map is generated from uploads, not from simulation.

## Months 11-12: Release

- Tag v1.0 for hardware and software.
- Write the protocol notes and the contribution guide.
- Run one public workshop or write-up for a local amateur radio group.
- Done when: an outside person has built a station and uploaded a pass.

## Risks

- Antenna performance depends on site. Measure before building the second unit.
- Regulation: check licence rules for each band in each country before transmitting. This plan is receive-only.
- Time sync errors break Doppler correction. Verify timing before trusting any decode.
