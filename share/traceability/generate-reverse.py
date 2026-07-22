#!/usr/bin/env python3
"""Generate code-to-report.yaml from the canonical report-to-code.yaml.

Usage:
    python3 share/traceability/generate-reverse.py

Output:
    share/traceability/code-to-report.yaml
"""

import yaml
import os
import sys
from collections import defaultdict

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
CANONICAL = os.path.join(SCRIPT_DIR, "report-to-code.yaml")
OUTPUT = os.path.join(SCRIPT_DIR, "code-to-report.yaml")


def load_canonical(path):
    with open(path) as f:
        return yaml.safe_load(f)


def generate(entries):
    # Build reverse index: file path -> list of (concept, report_ids, relationship)
    # We index by both path and individual symbol.
    by_path = defaultdict(list)
    by_symbol = defaultdict(list)

    for entry in entries:
        report_id = entry.get("id", "unknown")
        concepts = entry.get("concepts", [])
        status = entry.get("status", "unknown")

        for impl in entry.get("implementation", []):
            path = impl.get("path", "")
            relationship = impl.get("relationship", "unknown")
            symbols = impl.get("symbols", [])

            key = (path, relationship, concepts, status)
            by_path[path].append(key)

            for sym in symbols:
                by_symbol[sym].append({
                    "file": path,
                    "report_id": report_id,
                    "relationship": relationship,
                })

    # Build the reverse mapping entries
    result = []

    # Sort paths for deterministic output
    for path in sorted(by_path.keys()):
        entries_for_path = by_path[path]
        # Collect unique report_ids, concepts, relationships
        report_ids = sorted(set(
            entry["id"] for entry in entries
            for impl in entry.get("implementation", [])
            if impl.get("path") == path
        ))
        all_concepts = set()
        for _, rel, concepts, status in entries_for_path:
            for c in concepts:
                all_concepts.add(c)
        relationships = sorted(set(rel for _, rel, _, _ in entries_for_path))
        statuses = sorted(set(st for _, _, _, st in entries_for_path))

        # Determine primary relationship
        primary_rel = "supporting"
        if "direct" in relationships:
            primary_rel = "direct"
        elif "verification" in relationships:
            primary_rel = "verification"
        elif "planned" in relationships:
            primary_rel = "planned"

        entry = {
            "code": {"path": path},
            "concept": list(all_concepts),
            "report": sorted(report_ids),
            "relationship": primary_rel,
        }

        # Add change impact hints
        if primary_rel == "direct":
            entry["change_impact"] = "Changes definitely affect reported implementation details"
        elif primary_rel == "supporting":
            entry["change_impact"] = "Changes may affect supporting context in report"
        elif primary_rel == "verification":
            entry["change_impact"] = "Changes may affect testing/evaluation sections"
        elif primary_rel == "generated":
            entry["change_impact"] = "Regenerate report artifacts after source changes"
        elif primary_rel == "planned":
            entry["change_impact"] = "Future work section may need updating"

        result.append(entry)

    return result


def main():
    entries = load_canonical(CANONICAL)
    reverse = generate(entries)

    with open(OUTPUT, "w") as f:
        f.write("# Code-to-Report Reverse Mapping\n")
        f.write("# Auto-generated from report-to-code.yaml.\n")
        f.write("# Do not edit manually — run generate-reverse.py instead.\n")
        f.write(f"# Generation date: see git history\n")
        f.write("\n")
        yaml.dump(reverse, f, default_flow_style=False, sort_keys=False, allow_unicode=True)

    print(f"Generated {OUTPUT} with {len(reverse)} entries")
    print(f"Source: {CANONICAL}")


if __name__ == "__main__":
    main()
