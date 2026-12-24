# Validation report

## Performed in the editing workspace

- PASS: dependency-free structure check (scripts/check_structure.py), including
  10 declared application tables, 6 database role labels, legacy role guards
  and frontend/backend module registration.
- PASS: original initial migration, Cargo.toml, Cargo.lock, flake.nix and
  flake.lock compared byte-for-byte against the supplied ZIP; unchanged.
- Attempted: cargo check --workspace — blocked: cargo: command not found.
- Attempted: cargo test --workspace --exclude randevum-frontend — blocked:
  cargo: command not found.
- Rust/Cargo, Nix, Trunk and PostgreSQL are unavailable in the editing
  environment. No database migration, integration test, compiler validation or
  browser test was executed. These are not claimed as passing.
- Added PostgreSQL integration tests for role isolation, record ownership,
  nursing assignment, unpublished/published prescriptions, payment visibility,
  and schema counts. Run them on WSL using the README instructions.
- Static checks are intentionally limited; compiler errors, SQL runtime errors
  and other authorization or concurrency bugs may remain.

Use only synthetic test records. This is not production healthcare software.
