# Universal Media Hub (UMH) — Request for Comments (RFC) Process

The RFC (Request for Comments) process provides a consistent, transparent, and collaborative mechanism for proposing major architectural modifications, wire-protocol updates, public API changes, and governance revisions to Universal Media Hub.

---

## 1. When is an RFC Required?

An RFC is **required** before implementing any change that:
- Introduces a new crate to the Cargo workspace or adds a standalone daemon service.
- Modifies cryptographic protocols, pairing handshakes, key derivation, or token formats.
- Alters the WebAssembly Plugin Host ABI, capability permission schema, or sandbox boundaries.
- Introduces breaking changes to public REST APIs, WebSocket protocols, or client SDK contracts.
- Adds new direct or transitive third-party dependencies requiring `deny.toml` license or ban exceptions.
- Changes the project's [Governance Model](file:///g:/universalMediaHub/GOVERNANCE.md) or [Code of Conduct](file:///g:/universalMediaHub/CODE_OF_CONDUCT.md).

An RFC is **not required** for:
- Routine bug fixes and defect remediations.
- Internal refactorings that preserve public API contracts and invariants.
- Documentation enhancements, guides, or typos.
- Test coverage additions or benchmark suites.

---

## 2. RFC Lifecycle States

Every RFC progresses through the following deterministic states:

```
┌─────────┐      ┌──────────────┐      ┌──────────┐      ┌─────────────┐
│  DRAFT  ├─────►│ UNDER_REVIEW ├─────►│ APPROVED ├─────►│ IMPLEMENTED │
└─────────┘      └──────┬───────┘      └──────────┘      └─────────────┘
                        │
                        ▼
                 ┌──────────────┐
                 │   REJECTED   │
                 └──────────────┘
```

1. **`DRAFT`:** The author is drafting the proposal. Open for early exploratory feedback.
2. **`UNDER_REVIEW`:** A Pull Request is opened with the RFC file named `0000-feature-name.md`. A minimum 14-day public review and discussion period begins.
3. **`APPROVED`:** Consensus is achieved among Area Maintainers (or a 2/3 Project Steering Committee majority). The PR is merged, assigned an official sequential number (e.g. `0002-feature-name.md`), and marked `APPROVED`.
4. **`IMPLEMENTED`:** The changes specified in the RFC are completely implemented, verified with tests, and released.
5. **`REJECTED`:** The proposal was evaluated and closed without adoption.
6. **`REPLACED`:** A previously approved RFC has been superseded by a newer RFC.

---

## 3. How to Submit an RFC

1. Copy [`docs/rfcs/RFC_TEMPLATE.md`](file:///g:/universalMediaHub/docs/rfcs/RFC_TEMPLATE.md) to `docs/rfcs/0000-my-proposal.md`.
2. Fill in all sections thoroughly, addressing motivation, technical design, backward compatibility, and security impact.
3. Open a Pull Request titled `RFC: <Feature Name>`.
4. Solicit feedback from Maintainers and community members in the PR discussion.

---

## 4. RFC Index

| RFC Number | Title | Author(s) | Status | Date Approved |
|---|---|---|---|---|
| [RFC 0001](file:///g:/universalMediaHub/docs/rfcs/0001-core-architecture-and-extensibility.md) | Universal Media Hub Core Architecture & Extensibility Model | UMH Architecture Team | `IMPLEMENTED` | 2026-11-29 |
