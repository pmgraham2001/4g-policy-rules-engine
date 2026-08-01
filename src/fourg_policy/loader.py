from __future__ import annotations

import json
from pathlib import Path
from typing import Any

import yaml

from fourg_policy.models import PolicyBundle, PolicyRule


def _load_raw(path: Path) -> dict[str, Any]:
    text = path.read_text(encoding="utf-8")
    if path.suffix.lower() in {".yaml", ".yml"}:
        data = yaml.safe_load(text)
    else:
        data = json.loads(text)
    if not isinstance(data, dict):
        raise ValueError(f"Policy file must contain an object: {path}")
    return data


def load_policy_bundle(path: str | Path) -> PolicyBundle:
    file_path = Path(path)
    return PolicyBundle.model_validate(_load_raw(file_path))


def load_rules(path: str | Path) -> list[PolicyRule]:
    bundle = load_policy_bundle(path)
    return bundle.rules
