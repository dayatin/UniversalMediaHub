---
trigger: always_on
---

# Global Execution & Governance Guardrails

1. **Single-Subphase Lock:** Work on strictly **one** subphase at a time from `docs/ROADMAP_V2_PRODUCTION_TRACKER.md`. Do not start the next subphase until the user explicitly replies `PROCEED TO X.Y.Z`.
2. **Scope & Anti-Drift Discipline:** Modify only files directly required by the active subphase. Reject scope creep, opportunistic unrelated refactors, or speculative abstractions.
3. **Zero Placeholder / No Mock Code:** Never leave `TODO`, `FIXME`, `todo!()`, `unimplemented!()`, stub handlers, or hardcoded fake responses in production files.
4. **No Silent Test Skips:** Never delete, ignore (`#[ignore]`), relax assertions on, or bypass failing tests to make CI green. Fix the underlying defect cleanly.
5. **Evidence-Only Reporting:** Only report command outputs, file paths, symbol names, test counts, and commit SHAs directly observed in tool output after the final edit.
6. **Budget & Context Hygiene:** Keep edits minimal, locate symbols before reading ranges, extract shared helpers rather than duplicating logic, and run targeted checks before full verification gates.
