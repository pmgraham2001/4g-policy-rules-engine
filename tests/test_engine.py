from datetime import datetime

import pytest

from fourg_policy.engine import PolicyEngine
from fourg_policy.loader import load_policy_bundle
from fourg_policy.models import (
    Action,
    ActionType,
    Condition,
    EngineConfig,
    EvaluationMode,
    MatchMode,
    Operator,
    PolicyRule,
    SessionContext,
    SubscriberTier,
)


def test_numeric_and_membership_operators():
    rule = PolicyRule(
        id="r1",
        name="quota",
        priority=1,
        conditions=[
            Condition(field="bytes_used_monthly", operator=Operator.GTE, value=1000),
            Condition(field="apn", operator=Operator.IN, value=["internet", "mms"]),
        ],
        actions=[Action(type=ActionType.LIMIT_BANDWIDTH, params={"dl_kbps": 100, "ul_kbps": 50})],
    )
    engine = PolicyEngine([rule])
    decision = engine.evaluate(
        SessionContext(subscriber_id="s1", apn="internet", bytes_used_monthly=1500)
    )
    assert decision.bandwidth == {"dl_kbps": 100, "ul_kbps": 50}


def test_any_match_mode():
    rule = PolicyRule(
        id="r2",
        name="any",
        priority=1,
        match_mode=MatchMode.ANY,
        conditions=[
            Condition(field="apn", operator=Operator.EQ, value="video"),
            Condition(field="roaming", operator=Operator.EQ, value=True),
        ],
        actions=[Action(type=ActionType.LOG, params={"message": "hit"})],
    )
    engine = PolicyEngine([rule])
    decision = engine.evaluate(SessionContext(subscriber_id="s1", apn="internet", roaming=True))
    assert "hit" in decision.audit


def test_first_match_stops():
    rules = [
        PolicyRule(
            id="high",
            name="high",
            priority=1,
            actions=[Action(type=ActionType.BLOCK, params={"reason": "first"})],
        ),
        PolicyRule(
            id="low",
            name="low",
            priority=2,
            actions=[Action(type=ActionType.ALLOW, params={})],
        ),
    ]
    engine = PolicyEngine(rules)
    decision = engine.evaluate(SessionContext(subscriber_id="s1", apn="internet"))
    assert decision.allowed is False
    assert len(decision.matched_rules) == 1


def test_accumulate_mode():
    rules = [
        PolicyRule(
            id="a",
            name="a",
            priority=1,
            stop_on_match=False,
            actions=[Action(type=ActionType.LOG, params={"message": "one"})],
        ),
        PolicyRule(
            id="b",
            name="b",
            priority=2,
            stop_on_match=False,
            actions=[Action(type=ActionType.LOG, params={"message": "two"})],
        ),
    ]
    engine = PolicyEngine(rules, config=EngineConfig(evaluation_mode=EvaluationMode.ACCUMULATE))
    decision = engine.evaluate(SessionContext(subscriber_id="s1", apn="internet"))
    assert len(decision.matched_rules) == 2


def test_default_policy_bundle():
    bundle = load_policy_bundle("policies/default.yaml")
    engine = PolicyEngine.from_bundle(bundle)
    decision = engine.evaluate(
        SessionContext(
            subscriber_id="s1",
            apn="enterprise",
            subscriber_tier=SubscriberTier.ENTERPRISE,
        )
    )
    assert decision.qos is not None
    assert decision.qos["qci"] == 6


def test_roaming_block_rule():
    bundle = load_policy_bundle("policies/default.yaml")
    engine = PolicyEngine.from_bundle(bundle)
    decision = engine.evaluate(
        SessionContext(
            subscriber_id="s1",
            apn="internet",
            subscriber_tier=SubscriberTier.PREPAID,
            roaming=True,
            location_mcc_mnc="46000",
        )
    )
    assert decision.allowed is False
    assert decision.block_reason is not None


def test_custom_tag_condition():
    rule = PolicyRule(
        id="tag-rule",
        name="tag",
        priority=1,
        conditions=[Condition(field="account_status", operator=Operator.EQ, value="suspended")],
        actions=[Action(type=ActionType.REDIRECT, params={"url": "https://pay.example.com"})],
    )
    engine = PolicyEngine([rule])
    decision = engine.evaluate(
        SessionContext(
            subscriber_id="s1",
            apn="internet",
            tags={"account_status": "suspended"},
        )
    )
    assert decision.redirect_url == "https://pay.example.com"
