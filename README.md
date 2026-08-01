# 4G Policy Rules Engine

A lightweight **4G/LTE policy and charging rules engine** modeled after PCRF/PCF behavior. It evaluates subscriber session context against prioritized policy rules and returns QoS, bandwidth, charging, redirect, and access-control decisions.

## Features

- Priority-ordered rule evaluation (first-match or accumulate modes)
- Rich condition operators: `eq`, `ne`, `gt`, `gte`, `lt`, `lte`, `in`, `not_in`, `matches`, `between`, `exists`, `not_exists`
- PCRF-style actions: QoS profile, bandwidth limits, charging rules, redirect, block, allow, audit log
- Session context fields: APN, RAT type, IMSI/IMEI, roaming, quota usage, time-of-day, custom tags
- YAML/JSON policy bundles with hot reload via API
- Natural-language policy compiler (`compile-policies`) for operator-friendly authoring
- CLI for quick evaluation and FastAPI REST service

## Quick start (Rust)

```powershell
cd C:\Users\pmgra\4g-policy-rules-engine

# Build and test
cargo test

# Evaluate a session against default policies
cargo run --bin fourg-policy -- --apn enterprise --tier enterprise

# Compile natural-language policies to YAML
cargo run --bin compile-policies -- -i policies/nl/default.txt -o policies/generated/default.yaml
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

## Natural-language policies

Author policies in `policies/nl/*.txt` using a controlled grammar, then compile to YAML:

```text
bundle: default-lte-policies
version: 1.0
default: allow reason "default allow"

rule prepaid-fup "Prepaid fair usage throttle" priority 30
when subscriber is prepaid and quota >= 5 gb
then limit bandwidth dl 512 kbps ul 128 kbps
then set qos qci 9 arp 8
then log "prepaid FUP throttle applied"
end
```

Supported syntax:

| Kind | Examples |
|---|---|
| Conditions | `subscriber is prepaid`, `roaming`, `apn in (enterprise, corp-vpn)`, `quota >= 5 gb`, `hour between 17 and 22`, `account status is suspended` |
| Actions | `block reason "..."`, `allow`, `redirect to "https://..."`, `limit bandwidth dl 512 kbps ul 128 kbps`, `set qos qci 6 arp 2 gbr dl 50000 kbps ul 20000 kbps`, `charge rating group 100 service enterprise-data`, `log "..."` |

Compile one file or a whole directory:

```powershell
cargo run --bin compile-policies -- -i policies/nl/default.txt -o policies/generated/default.yaml
cargo run --bin compile-policies -- -i policies/nl -o policies/generated
```

The compiler validates output by loading it back through the policy loader before writing.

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
    nl/parser.rs           # Natural-language compiler
    bin/fourg_policy.rs    # CLI
    bin/compile_policies.rs
  tests/engine_tests.rs
  tests/compile_tests.rs
src/fourg_policy/          # Python implementation
  models.py
  operators.py
  engine.py
  loader.py
  cli.py
  api.py
policies/
  default.yaml             # Shared policy bundle
  nl/default.txt           # Natural-language source
  generated/               # Compiled YAML output
tests/
  test_engine.py
```

## Extending

Add custom context via `SessionContext.tags` and reference those fields in rule conditions. For production integration, wire the engine into your PGW/SMF policy interface or subscriber provisioning pipeline and persist rule bundles in your policy store.
