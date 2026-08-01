# 4G Policy Rules Engine

A lightweight **4G/LTE policy and charging rules engine** modeled after PCRF/PCF behavior. It evaluates subscriber session context against prioritized policy rules and returns QoS, bandwidth, charging, redirect, and access-control decisions.

## Features

- Priority-ordered rule evaluation (first-match or accumulate modes)
- Rich condition operators: `eq`, `ne`, `gt`, `gte`, `lt`, `lte`, `in`, `not_in`, `matches`, `between`, `exists`, `not_exists`
- PCRF-style actions: QoS profile, bandwidth limits, charging rules, redirect, block, allow, audit log
- Session context fields: APN, RAT type, IMSI/IMEI, roaming, quota usage, time-of-day, custom tags
- YAML/JSON policy bundles with hot reload via API
- CLI for quick evaluation and FastAPI REST service

## Quick start (Rust)

```powershell
cd C:\Users\pmgra\4g-policy-rules-engine

# Build and test
cargo test

# Evaluate a session against default policies
cargo run --bin fourg-policy -- --apn enterprise --tier enterprise
```

## Quick start (Python)

```powershell
cd C:\Users\pmgra\4g-policy-rules-engine
python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -e ".[dev]"

# Evaluate a session against default policies
fourg-policy --apn enterprise --tier enterprise

# Run tests
pytest

# Start API
uvicorn fourg_policy.api:app --reload
```

## Policy example

```yaml
rules:
  - id: prepaid-fup
    name: Prepaid fair usage throttle
    priority: 30
    conditions:
      - field: subscriber_tier
        operator: eq
        value: prepaid
      - field: bytes_used_monthly
        operator: gte
        value: 5368709120
    actions:
      - type: limit_bandwidth
        params:
          dl_kbps: 512
          ul_kbps: 128
```

## API

`POST /evaluate`

```json
{
  "context": {
    "subscriber_id": "sub-001",
    "apn": "internet",
    "subscriber_tier": "prepaid",
    "bytes_used_monthly": 6000000000,
    "roaming": false
  }
}
```

Returns a `PolicyDecision` with merged actions, QoS, bandwidth, charging, redirect, and audit trail.

## Architecture

```mermaid
flowchart LR
  A[Session Context] --> B[Policy Engine]
  C[Policy Bundle YAML/JSON] --> B
  B --> D[Matched Rules]
  D --> E[Policy Decision]
  E --> F[QoS / Bandwidth / Charging / Redirect / Block]
```

## Project layout

```
fourg-policy/              # Rust implementation (primary)
  src/
    models.rs              # Rules, conditions, actions, session context
    operators.rs           # Condition evaluation
    engine.rs              # Core policy engine
    loader.rs              # YAML/JSON policy loading
    bin/fourg_policy.rs    # CLI
  tests/engine_tests.rs
src/fourg_policy/          # Python implementation
  models.py
  operators.py
  engine.py
  loader.py
  cli.py
  api.py
policies/
  default.yaml             # Shared policy bundle
tests/
  test_engine.py
```

## Extending

Add custom context via `SessionContext.tags` and reference those fields in rule conditions. For production integration, wire the engine into your PGW/SMF policy interface or subscriber provisioning pipeline and persist rule bundles in your policy store.
