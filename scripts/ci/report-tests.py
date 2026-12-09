"""Record measured test results and package size for a single revision."""

import argparse
import json
import os
from pathlib import Path
import re
import xml.etree.ElementTree as ET


def report(args):
    suites = []
    for xml in args.junit:
        root = ET.parse(xml).getroot()
        cases = list(root.iter("testcase"))
        if not cases:
            raise ValueError(f"No tests in {xml}")
        suites.append({"suite": xml.stem, "tests": len(cases),
                       "failed": sum(case.find("failure") is not None or case.find("error") is not None for case in cases),
                       "skipped": sum(case.find("skipped") is not None for case in cases),
                       "seconds": round(sum(float(case.get("time", 0)) for case in cases), 3)})
    if args.cargo:
        results = re.findall(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;.*?finished in ([\d.]+)s",
                             args.cargo.read_text(encoding="utf-8", errors="replace"))
        if not results or not sum(int(row[0]) + int(row[1]) for row in results):
            raise ValueError("Cargo did not report any executed tests")
        suites.append({"suite": "Rust", "tests": sum(sum(map(int, r[:3])) for r in results),
                       "failed": sum(int(r[1]) for r in results), "skipped": sum(int(r[2]) for r in results),
                       "seconds": round(sum(float(r[3]) for r in results), 3)})
    if args.unittest:
        log = args.unittest.read_text(encoding="utf-8", errors="replace")
        result = re.search(r"^Ran (\d+) tests? in ([\d.]+)s$", log, re.MULTILINE)
        if not result or int(result[1]) == 0:
            raise ValueError("unittest did not report any tests")
        suites.append({"suite": "Measurements, translations and packaging", "tests": int(result[1]),
                       "failed": sum(int(n) for n in re.findall(r"(?:failures|errors)=(\d+)", log)),
                       "skipped": sum(map(int, re.findall(r"skipped=(\d+)", log))),
                       "seconds": float(result[2])})
    record = {"commit": os.environ.get("GITHUB_SHA"), "runner": os.environ.get("RUNNER_OS"), "suites": suites}
    summary = ["### Automated tests", "", "| Suite | Tests | Failed | Skipped | Test time |",
               "|---|---:|---:|---:|---:|"]
    for s in suites:
        summary.append("| {suite} | {tests} | {failed} | {skipped} | {seconds:.3f} s |".format(**s))
    if args.package:
        record["package_bytes"] = args.package.stat().st_size
        summary += ["", f"Windows x64 package · {record['package_bytes'] / 2**20:.1f} MiB"]
    args.output.write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    if path := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(path, "a", encoding="utf-8") as out:
            print("\n".join(summary), file=out)
    print("\n".join(summary))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--junit", type=Path, nargs="+", required=True)
    parser.add_argument("--cargo", type=Path)
    parser.add_argument("--unittest", type=Path)
    parser.add_argument("--package", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    report(parser.parse_args())
