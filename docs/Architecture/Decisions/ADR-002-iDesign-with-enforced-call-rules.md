# ADR-002 iDesign with enforced call rules

- **Status:** accepted
- **Context:** The domain is full of volatile areas (protocols, slicers, profiles, policies). See [[Architecture/Volatilities]].
- **Decision:** Decompose by volatility into Managers, Engines, ResourceAccess and Utilities ([[Architecture/Service-architecture]]). Each service is a crate. The Cargo dependency graph enforces the call rules, and `cargo xtask arch` fails CI on a violation. Managers talk to each other only through queued events.
- **Consequences:** More crates than a naive layout, and some indirection (for example, readiness is shared through FleetAccess, gap G-1). In return, changes stay local: Ri +0.76 against the naive design ([[Architecture/Residuality-analysis]]).
