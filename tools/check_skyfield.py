#!/usr/bin/env python3
"""Independent check of nodeorbit pass times using skyfield.

usage: check_skyfield.py ELEMENTS_FILE SATELLITE_NAME LAT LON ALT_M START_UTC HOURS MIN_ELEV

START_UTC is "YYYY-MM-DD HH:MM:SS". Prints rise and set times in the same
format as `nodeorbit passes`, so the two outputs can be compared directly.
Needs: pip install skyfield
"""
import sys
from datetime import datetime, timedelta, timezone

from skyfield.almanac import find_discrete
from skyfield.api import EarthSatellite, load, wgs84


def main() -> int:
    path, name, lat, lon, alt_m, start_text, hours, min_elev = sys.argv[1:9]
    lines = [l.rstrip() for l in open(path) if l.strip()]
    idx = next(i for i, l in enumerate(lines) if l.strip() == name)
    ts = load.timescale()
    sat = EarthSatellite(lines[idx + 1], lines[idx + 2], name, ts)
    station = wgs84.latlon(float(lat), float(lon), elevation_m=float(alt_m))
    diff = sat - station

    t0 = datetime.strptime(start_text, "%Y-%m-%d %H:%M:%S").replace(tzinfo=timezone.utc)
    t1 = t0 + timedelta(hours=float(hours))
    threshold = float(min_elev)

    def above(times):
        alt, _, _ = diff.at(times).altaz()
        return alt.degrees >= threshold

    above.step_days = 1 / 1440
    times, events = find_discrete(ts.from_datetime(t0), ts.from_datetime(t1), above)
    rise = None
    for tm, ev in zip(times, events):
        stamp = tm.utc_datetime().strftime("%Y-%m-%d %H:%M:%S")
        if ev:
            rise = stamp
        elif rise is not None:
            print(f"rise {rise}  set {stamp}")
            rise = None
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
