## Pull Request Description

### Summary of Changes
<!-- Provide a clear, concise explanation of the changes made and the motivation behind them. -->

### Type of Change
- [ ] Bug fix (non-breaking change fixing an issue)
- [ ] New feature (non-breaking change adding functionality)
- [ ] Breaking change (fix or feature that causes existing functionality to not work as expected)
- [ ] Documentation update
- [ ] Performance optimization / refactoring

---

## Subsystem Impact
- [ ] Core / Crypto / Identity (`crates/umh-core`, `umh-crypto`, `umh-identity`, `umh-security`)
- [ ] Storage / Files / Indexing (`crates/umh-storage`, `umh-files`, `umh-indexing`)
- [ ] Media / Streaming (`crates/umh-media`, `umh-streaming`)
- [ ] Networking / Federation / Relay (`crates/umh-networking`, `umh-federation`, `services/relay`)
- [ ] REST API / Server (`crates/umh-api`, `services/host`)
- [ ] Developer Ecosystem & SDKs (`crates/umh-sdk`, `umh-pdk`, `umh-cli`, `packages/*`)
- [ ] Frontend / Web / Clients (`apps/web`, `apps/desktop`, `apps/mobile`, `apps/tv`)

---

## Verification & Pre-Commit Checklist
- [ ] My code adheres to the project coding standards and `#![forbid(unsafe_code)]` invariant.
- [ ] `cargo fmt --all -- --check` passes with zero formatting issues.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes with zero warnings.
- [ ] All automated tests pass (`cargo test --workspace --all-targets`).
- [ ] License and supply chain audit passes (`cargo deny check licenses bans sources`).
- [ ] TypeScript / Python SDK checks pass (if modifying SDKs).
- [ ] Master pre-commit check (`./scripts/check.ps1` or `./scripts/check.sh`) executed and passed.
- [ ] Applicable documentation has been updated.

---

## Related Issue / RFC
Closes #<!-- issue number -->  
Related RFC: <!-- link to docs/rfcs/XXXX if applicable -->
