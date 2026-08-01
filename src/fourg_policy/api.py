from __future__ import annotations

from pathlib import Path

from fastapi import FastAPI, HTTPException
from pydantic import BaseModel, Field

from fourg_policy.engine import PolicyEngine
from fourg_policy.loader import load_policy_bundle
from fourg_policy.models import PolicyDecision, SessionContext

DEFAULT_POLICY = Path(__file__).resolve().parents[2] / "policies" / "default.yaml"

app = FastAPI(
    title="4G Policy Rules Engine",
    description="PCRF-style LTE policy evaluation API",
    version="0.1.0",
)
engine = PolicyEngine.from_bundle(load_policy_bundle(DEFAULT_POLICY))


class EvaluateRequest(BaseModel):
    context: SessionContext
    policy_path: str | None = None


class ReloadRequest(BaseModel):
    policy_path: str = Field(default=str(DEFAULT_POLICY))


@app.get("/health")
def health() -> dict[str, str]:
    return {"status": "ok"}


@app.get("/rules")
def list_rules() -> dict[str, object]:
    return {
        "count": len(engine.rules),
        "rules": [rule.model_dump(mode="json") for rule in engine.rules],
    }


@app.post("/evaluate", response_model=PolicyDecision)
def evaluate(request: EvaluateRequest) -> PolicyDecision:
    active_engine = engine
    if request.policy_path:
        try:
            active_engine = PolicyEngine.from_bundle(load_policy_bundle(request.policy_path))
        except (OSError, ValueError) as exc:
            raise HTTPException(status_code=400, detail=str(exc)) from exc
    return active_engine.evaluate(request.context)


@app.post("/reload")
def reload_policies(request: ReloadRequest) -> dict[str, object]:
    global engine
    try:
        engine = PolicyEngine.from_bundle(load_policy_bundle(request.policy_path))
    except (OSError, ValueError) as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return {"reloaded": True, "rule_count": len(engine.rules)}
