#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Run finite TLC safety checks and require specific negative-control failures."""

import argparse
import os
from pathlib import Path
import re
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jar", required=True, type=Path, help="Path to tla2tools.jar")
    parser.add_argument("--java", default="java", help="Java executable (default: java)")
    args = parser.parse_args()
    jar = args.jar.resolve(strict=True)
    model = Path(__file__).with_name("CacheCoherence.tla").resolve()
    config = model.with_suffix(".cfg").read_text()
    cases = [
        ("concurrent", {}, None),
        ("no-environment", {"HasEnvironment = TRUE": "HasEnvironment = FALSE"}, None),
        ("single-layer", {"LayerCount = 2": "LayerCount = 1"}, None),
        ("retained-generations",
         {"Readers = {r1, r2}": "Readers = {r1}", "MaxSnapshots = 2": "MaxSnapshots = 3"},
         None),
        ("caller-mutation", {'Fault = "None"': 'Fault = "CallerMutation"'},
         "ReaderStability"),
        ("early-ack", {'Fault = "None"': 'Fault = "EarlyAck"'},
         "NoEarlyAcknowledgement"),
        ("mixed-environment", {'Fault = "None"': 'Fault = "MixedEnvironment"'},
         "SingleEnvironment"),
        ("torn-publication", {'Fault = "None"': 'Fault = "TornPublication"'},
         "PublishedSnapshotsValid"),
        ("reachable-concurrent-generations", {}, "NoOverlappingGenerations"),
        ("reachable-retained-sub-after-shutdown",
         {"Readers = {r1, r2}": "Readers = {r1}", "MaxSnapshots = 2": "MaxSnapshots = 3"},
         "NoRetainedSubAfterTwoReplacements"),
    ]
    for name, replacements, expected in cases:
        case_config = config
        for old, new in replacements.items():
            if case_config.count(old) != 1:
                raise RuntimeError(f"Expected exactly one config entry: {old}")
            case_config = case_config.replace(old, new)
        if name.startswith("reachable-"):
            case_config += f"\nINVARIANT {expected}\n"
        with tempfile.TemporaryDirectory(prefix="conspiracy-tlc-") as directory:
            work = Path(directory)
            cfg = work / f"{name}.cfg"
            cfg.write_text(case_config)
            result = subprocess.run(
                [args.java, "-Xmx1g", "-XX:+UseParallelGC", "-cp", str(jar),
                 "tlc2.TLC", "-workers", "1", "-metadir", str(work / "states"),
                 "-config", str(cfg), str(model)],
                cwd=work, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                text=True, env={**os.environ, "LC_ALL": "C"},
                check=False,
            )
        violations = re.findall(r"Invariant (\w+) is violated", result.stdout)
        if expected is None:
            passed = (result.returncode == 0 and not violations
                      and "Model checking completed. No error has been found." in result.stdout)
        else:
            passed = result.returncode == 12 and violations == [expected]
        if not passed:
            print(result.stdout, flush=True)
            raise SystemExit(f"FAIL {name}: exit {result.returncode}, expected {expected or 'success'}")
        counts = re.search(r"[\d,]+ states generated, [\d,]+ distinct states found.*",
                           result.stdout)
        if name.startswith("reachable-"):
            detail = f"witness violating {expected}"
        else:
            detail = f"counterexample to {expected}" if expected else "all invariants hold"
        print(f"PASS {name}: {detail}", flush=True)
        if counts:
            print(f"  {counts.group()}", flush=True)


if __name__ == "__main__":
    main()
