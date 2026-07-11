task: "Full review of the recode pipeline. Find gaps, bugs, errors across: parser, name resolution, type checker, diagnostics, HIR lowering, optimization passes, EXRAIL lowering, ExrailProgram coverage, pipeline data flow, and any other issues."
done_criteria: "Create a comprehensive report, return control back to me, letting me add some input and discuss the approaches to take in order to fix these (and possibly make sure the bugs identified are actual bugs) and then start fixing after the discussion"
max_iterations: 3
extra_constraints: "None"
iteration: 2
status: done
phase: 2
plan_file: .planning/ultrawork/PLAN.md
research_file: .planning/ultrawork/RESEARCH.md
last_action: "Phase 2 plan created — deep-dive verification of 10 audit areas"
next_action: "Execute Phase A workstreams, then assemble REPORT.md, then deliver to user"
