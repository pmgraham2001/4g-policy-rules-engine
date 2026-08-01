# AGENTS.md

## Cursor Cloud specific instructions

This repo contains two parallel implementations of the same 4G/LTE policy engine that
share the policy bundle in `policies/default.yaml`:

- Rust (primary): workspace crate `fourg-policy` (CLI + library, tests in `fourg-policy/tests`).
- Python: package `src/fourg_policy` (CLI + FastAPI service, tests in `tests/`).

### Toolchain gotcha (Rust)

`Cargo.lock` pins `clap 4.6.5`, which requires the `edition2024` feature. The default
system toolchain may be too old (e.g. 1.83) and will fail with
`feature 'edition2024' is required`. A recent stable toolchain (>= 1.85) is installed and
selected via `rustup default stable`; the update script re-asserts this. Do not downgrade.

### Python environment

Python deps live in a virtualenv at `.venv` (git-ignored). It is created and populated by the
update script. Run Python tooling via `.venv/bin/...` (e.g. `.venv/bin/pytest`,
`.venv/bin/fourg-policy`, `.venv/bin/uvicorn`) or activate with `source .venv/bin/activate`.

### Running / testing / linting

Standard commands (see `README.md` and `pyproject.toml`):

- Rust: `cargo build`, `cargo test`, `cargo run --bin fourg-policy -- --apn enterprise --tier enterprise`.
- Rust lint: `cargo clippy --all-targets` and `cargo fmt --check` (both currently report
  pre-existing warnings/diffs; they run fine — do not treat existing findings as your regressions).
- Python: `.venv/bin/pytest`, `.venv/bin/fourg-policy --apn enterprise --tier enterprise`.
- Python API: `.venv/bin/uvicorn fourg_policy.api:app --host 127.0.0.1 --port 8080`
  then `GET /health`, `GET /rules`, `POST /evaluate` (body `{"context": {...SessionContext}}`).

The API loads `policies/default.yaml` at import time; use `POST /reload` (or restart) after
editing the bundle. There is no linter configured for the Python side.
