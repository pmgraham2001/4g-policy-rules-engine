from __future__ import annotations

from datetime import UTC, datetime
from enum import Enum
from typing import Any, Literal

from pydantic import BaseModel, Field, field_validator


class Operator(str, Enum):
    EQ = "eq"
    NE = "ne"
    GT = "gt"
    GTE = "gte"
    LT = "lt"
    LTE = "lte"
    IN = "in"
    NOT_IN = "not_in"
    MATCHES = "matches"
    BETWEEN = "between"
    EXISTS = "exists"
    NOT_EXISTS = "not_exists"


class MatchMode(str, Enum):
    ALL = "all"
    ANY = "any"


class RatType(str, Enum):
    LTE = "LTE"
    EUTRAN = "EUTRAN"
    NR_NSA = "NR_NSA"
    UNKNOWN = "UNKNOWN"


class SubscriberTier(str, Enum):
    PREPAID = "prepaid"
    POSTPAID = "postpaid"
    ENTERPRISE = "enterprise"
    ROAMING = "roaming"


class Condition(BaseModel):
    field: str
    operator: Operator
    value: Any = None

    @field_validator("field")
    @classmethod
    def normalize_field(cls, value: str) -> str:
        return value.strip().lower()


class ActionType(str, Enum):
    SET_QOS = "set_qos"
    LIMIT_BANDWIDTH = "limit_bandwidth"
    BLOCK = "block"
    REDIRECT = "redirect"
    CHARGING_RULE = "charging_rule"
    ALLOW = "allow"
    LOG = "log"


class Action(BaseModel):
    type: ActionType
    params: dict[str, Any] = Field(default_factory=dict)


class PolicyRule(BaseModel):
    id: str
    name: str
    description: str = ""
    priority: int = 100
    enabled: bool = True
    match_mode: MatchMode = MatchMode.ALL
    conditions: list[Condition] = Field(default_factory=list)
    actions: list[Action] = Field(default_factory=list)
    stop_on_match: bool = True


class SessionContext(BaseModel):
    subscriber_id: str
    imsi: str | None = None
    imei: str | None = None
    apn: str
    rat_type: RatType = RatType.LTE
    subscriber_tier: SubscriberTier = SubscriberTier.POSTPAID
    location_mcc_mnc: str | None = None
    roaming: bool = False
    bytes_used_monthly: int = 0
    session_bytes: int = 0
    qci: int | None = None
    rating_group: int | None = None
    evaluated_at: datetime = Field(default_factory=lambda: datetime.now(UTC))
    tags: dict[str, Any] = Field(default_factory=dict)

    def get_field(self, name: str) -> Any:
        key = name.strip().lower()
        if key in self.tags:
            return self.tags[key]
        if key == "hour_of_day":
            return self.evaluated_at.hour
        if key == "day_of_week":
            return self.evaluated_at.weekday()
        if key == "apn":
            return self.apn.lower()
        if key == "rat_type":
            return self.rat_type.value
        if key == "subscriber_tier":
            return self.subscriber_tier.value
        return getattr(self, key, None)


class MatchedRule(BaseModel):
    rule_id: str
    rule_name: str
    priority: int
    actions: list[Action]


class PolicyDecision(BaseModel):
    allowed: bool = True
    matched_rules: list[MatchedRule] = Field(default_factory=list)
    merged_actions: list[Action] = Field(default_factory=list)
    qos: dict[str, Any] | None = None
    bandwidth: dict[str, int] | None = None
    charging_rule: dict[str, Any] | None = None
    redirect_url: str | None = None
    block_reason: str | None = None
    audit: list[str] = Field(default_factory=list)


class PolicyBundle(BaseModel):
    name: str
    version: str = "1.0"
    default_action: Action | None = None
    rules: list[PolicyRule] = Field(default_factory=list)


class EvaluationMode(str, Enum):
    FIRST_MATCH = "first_match"
    ACCUMULATE = "accumulate"


class EngineConfig(BaseModel):
    evaluation_mode: EvaluationMode = EvaluationMode.FIRST_MATCH
    default_allow: bool = True
