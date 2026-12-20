#!/usr/bin/env python3
"""Ringkas 3 pengukuran per varian menjadi satu berkas median.

    python3 infra/loadtest/bench-summary.py embedded units unit-group container

Membaca `infra/loadtest/bench-<varian>-{1,2,3}.json` (hasil
`infra/loadtest/bench-runtime.sh`) dan menulis `bench-<varian>.json` berisi
ketiga run + median. Nilai yang dirangkum: `startup_ms`, `rss_mib`,
`db_connections`, `http_p95_ms`.
"""

import json
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
METRICS = ("startup_ms", "rss_mib", "db_connections", "http_p95_ms")


def median(values):
    numeric = [value for value in values if isinstance(value, (int, float))]
    if len(numeric) != len(values) or not numeric:
        return None
    return statistics.median(numeric)


def _scope(targets) -> str:
    joined = ",".join(targets) if isinstance(targets, list) else str(targets)
    return (
        "systemd --user (bukan system slice)"
        if "unit:" in joined
        else "podman rootless"
    )


def summarize(variant: str) -> Path:
    runs = []
    for index in (1, 2, 3):
        path = HERE / f"bench-{variant}-{index}.json"
        if not path.is_file():
            raise SystemExit(f"berkas run tidak ada: {path}")
        runs.append(json.loads(path.read_text()))

    summary = {
        "variant": variant,
        "scope": _scope(runs[0].get("targets")),
        "kernel": runs[0].get("kernel"),
        "distro": runs[0].get("distro"),
        "systemd": runs[0].get("systemd"),
        "podman": runs[0].get("podman"),
        "targets": runs[0].get("targets"),
        "runs": [
            {
                "measured_at": run.get("measured_at"),
                **{metric: run.get(metric) for metric in METRICS},
            }
            for run in runs
        ],
        "median": {metric: median([run.get(metric) for run in runs]) for metric in METRICS},
    }
    out = HERE / f"bench-{variant}.json"
    out.write_text(json.dumps(summary, indent=2) + "\n")
    return out


def main() -> None:
    variants = sys.argv[1:] or ["embedded", "units", "unit-group", "container"]
    for variant in variants:
        print(summarize(variant))


if __name__ == "__main__":
    main()
