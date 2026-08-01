from __future__ import annotations

import argparse
import json
from pathlib import Path

from fourg_policy.engine import PolicyEngine
from fourg_policy.loader import load_policy_bundle
from fourg_policy.models import SessionContext


def _default_policy_path() -> Path:
    return Path(__file__).resolve().parents[2] / "policies" / "default.yaml"


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Evaluate 4G/LTE policy rules against a session")
    parser.add_argument(
        "--policy",
        type=Path,
        default=_default_policy_path(),
        help="Path to policy bundle (YAML or JSON)",
    )
    parser.add_argument("--subscriber-id", default="sub-001")
    parser.add_argument("--imsi", default="310150123456789")
    parser.add_argument("--apn", default="internet")
    parser.add_argument("--rat-type", default="LTE")
    parser.add_argument("--tier", dest="subscriber_tier", default="postpaid")
    parser.add_argument("--bytes-used-monthly", type=int, default=0)
    parser.add_argument("--roaming", action="store_true")
    parser.add_argument("--tag", action="append", default=[], help="Extra context tag key=value")
    return parser


def parse_tags(values: list[str]) -> dict[str, str]:
    tags: dict[str, str] = {}
    for item in values:
        if "=" not in item:
            raise SystemExit(f"Invalid tag '{item}', expected key=value")
        key, value = item.split("=", 1)
        tags[key.strip()] = value.strip()
    return tags


def main() -> None:
    args = build_parser().parse_args()
    bundle = load_policy_bundle(args.policy)
    engine = PolicyEngine.from_bundle(bundle)
    context = SessionContext(
        subscriber_id=args.subscriber_id,
        imsi=args.imsi,
        apn=args.apn,
        rat_type=args.rat_type,
        subscriber_tier=args.subscriber_tier,
        bytes_used_monthly=args.bytes_used_monthly,
        roaming=args.roaming,
        tags=parse_tags(args.tag),
    )
    decision = engine.evaluate(context)
    print(json.dumps(decision.model_dump(mode="json"), indent=2))


if __name__ == "__main__":
    main()
