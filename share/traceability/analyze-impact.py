#!/usr/bin/env python3
"""
Impact Analysis Tool
Analyzes which report sections may be affected by code changes.

Usage:
  python3 analyze-impact.py loco-core/src/optimizer/driver.rs
  python3 analyze-impact.py loco-core/src/parser/lexer.rs loco-core/src/parser/ast.rs
"""

import sys
import yaml
from pathlib import Path
from collections import defaultdict

def load_mapping(mapping_file):
    """Load code-to-report.yaml reverse mapping."""
    with open(mapping_file) as f:
        return yaml.safe_load(f) or []

def load_report_to_code(mapping_file):
    """Load report-to-code.yaml for section details."""
    with open(mapping_file) as f:
        return yaml.safe_load(f) or []

def confidence_for_relationship(relationship):
    """Map relationship type to confidence level."""
    mapping = {
        'direct': 'definite',
        'supporting': 'likely',
        'conceptual': 'possible',
        'verification': 'likely',
        'planned': 'possible',
        'historical': 'possible',
        'generated': 'possible',
    }
    return mapping.get(relationship, 'possible')

def analyze_files(changed_files, code_to_report, report_to_code):
    """
    Analyze impact of changed files.
    Returns a dict mapping report IDs to metadata.
    """
    impact = defaultdict(lambda: {
        'sections': [],
        'confidence': 'possible',
        'reasons': [],
        'affected_files': [],
        'relationship': None,
    })

    for changed_file in changed_files:
        # Normalize path for comparison
        changed_path = str(changed_file).lstrip('./')

        for entry in code_to_report:
            code_path = entry.get('code', {}).get('path', '').lstrip('./')

            if code_path == changed_path:
                relationship = entry.get('relationship', 'supporting')
                confidence = confidence_for_relationship(relationship)

                for report_id in entry.get('report', []):
                    if confidence in ['definite', 'likely'] or \
                       confidence == 'possible' and impact[report_id]['confidence'] == 'possible':
                        # Upgrade confidence if needed
                        if confidence in ['definite', 'likely']:
                            impact[report_id]['confidence'] = confidence
                        elif impact[report_id]['confidence'] == 'possible':
                            impact[report_id]['confidence'] = confidence

                    impact[report_id]['sections'].append(report_id)
                    impact[report_id]['affected_files'].append(changed_file)
                    impact[report_id]['relationship'] = relationship
                    impact[report_id]['reasons'].append(
                        f"File matches code-to-report mapping with '{relationship}' relationship"
                    )

    # Deduplicate
    for report_id in impact:
        impact[report_id]['sections'] = sorted(set(impact[report_id]['sections']))
        impact[report_id]['affected_files'] = sorted(set(impact[report_id]['affected_files']))

    return impact

def get_section_details(report_id, report_to_code):
    """Retrieve report section details."""
    for entry in report_to_code:
        if entry.get('id') == report_id:
            return entry
    return None

def format_output(impact, report_to_code):
    """Format impact analysis for display."""
    if not impact:
        print("\n✓ No affected report sections detected.\n")
        return

    print("\n" + "="*70)
    print("REPORT IMPACT ANALYSIS")
    print("="*70)

    # Group by confidence level
    by_confidence = defaultdict(list)
    for report_id in sorted(impact.keys()):
        conf = impact[report_id]['confidence']
        by_confidence[conf].append(report_id)

    # Print by confidence
    for conf_level in ['definite', 'likely', 'possible']:
        if conf_level not in by_confidence:
            continue

        print(f"\n[{conf_level.upper()}] These sections definitely/likely need review:")
        print("-" * 70)

        for report_id in sorted(by_confidence[conf_level]):
            details = get_section_details(report_id, report_to_code)
            if not details:
                print(f"  • {report_id} (details not found)")
                continue

            report_info = details.get('report', {})
            section = report_info.get('section', '?')
            chapter = report_info.get('file', '').split('/')[-1].replace('.tex', '')

            print(f"\n  • {report_id}")
            print(f"    {chapter} → {section}")

            concepts = details.get('concepts', [])
            if concepts:
                print(f"    Concepts: {', '.join(concepts[:3])}")

            print(f"    Confidence: {impact[report_id]['confidence']}")
            print(f"    Files: {', '.join(impact[report_id]['affected_files'])}")

    # Summary
    total = sum(len(ids) for ids in by_confidence.values())
    definite = len(by_confidence.get('definite', []))
    likely = len(by_confidence.get('likely', []))
    possible = len(by_confidence.get('possible', []))

    print("\n" + "="*70)
    print(f"SUMMARY: {total} sections affected ({definite} definite, "
          f"{likely} likely, {possible} possible)")
    print("="*70 + "\n")

def main():
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(1)

    script_dir = Path(__file__).parent

    # Load mappings
    code_to_report_file = script_dir / 'code-to-report.yaml'
    report_to_code_file = script_dir / 'report-to-code.yaml'

    if not code_to_report_file.exists():
        print(f"Error: {code_to_report_file} not found")
        sys.exit(1)

    code_to_report = load_mapping(code_to_report_file)
    report_to_code = load_report_to_code(report_to_code_file)

    # Analyze files
    changed_files = sys.argv[1:]
    impact = analyze_files(changed_files, code_to_report, report_to_code)

    # Output
    format_output(impact, report_to_code)

if __name__ == '__main__':
    main()
