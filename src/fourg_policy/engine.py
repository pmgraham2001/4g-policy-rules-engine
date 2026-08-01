from __future__ import annotations

from fourg_policy.models import (
    Action,
    ActionType,
    EngineConfig,
    EvaluationMode,
    MatchMode,
    MatchedRule,
    PolicyBundle,
    PolicyDecision,
    PolicyRule,
    SessionContext,
)
from fourg_policy.operators import evaluate_condition


class PolicyEngine:
    def __init__(
        self,
        rules: list[PolicyRule] | None = None,
        config: EngineConfig | None = None,
        default_action: Action | None = None,
    ) -> None:
        self.config = config or EngineConfig()
        self.default_action = default_action
        self.rules = sorted(rules or [], key=lambda rule: rule.priority)

    @classmethod
    def from_bundle(cls, bundle: PolicyBundle, config: EngineConfig | None = None) -> PolicyEngine:
        return cls(
            rules=bundle.rules,
            config=config or EngineConfig(),
            default_action=bundle.default_action,
        )

    def add_rule(self, rule: PolicyRule) -> None:
        self.rules.append(rule)
        self.rules.sort(key=lambda item: item.priority)

    def evaluate(self, context: SessionContext) -> PolicyDecision:
        decision = PolicyDecision(allowed=self.config.default_allow)
        matched: list[MatchedRule] = []

        for rule in self.rules:
            if not rule.enabled:
                continue
            if not self._rule_matches(rule, context):
                continue

            matched.append(
                MatchedRule(
                    rule_id=rule.id,
                    rule_name=rule.name,
                    priority=rule.priority,
                    actions=rule.actions,
                )
            )
            decision.audit.append(f"matched rule '{rule.id}' ({rule.name})")

            if self.config.evaluation_mode == EvaluationMode.FIRST_MATCH and rule.stop_on_match:
                break

        if not matched and self.default_action:
            matched.append(
                MatchedRule(
                    rule_id="default",
                    rule_name="default",
                    priority=9999,
                    actions=[self.default_action],
                )
            )
            decision.audit.append("applied default action")

        decision.matched_rules = matched
        decision.merged_actions = [action for item in matched for action in item.actions]
        self._apply_actions(decision)
        return decision

    def _rule_matches(self, rule: PolicyRule, context: SessionContext) -> bool:
        if not rule.conditions:
            return True

        results = [
            evaluate_condition(context.get_field(condition.field), condition.operator, condition.value)
            for condition in rule.conditions
        ]
        if rule.match_mode == MatchMode.ANY:
            return any(results)
        return all(results)

    def _apply_actions(self, decision: PolicyDecision) -> None:
        for action in decision.merged_actions:
            if action.type == ActionType.BLOCK:
                decision.allowed = False
                decision.block_reason = action.params.get("reason", "blocked by policy")
            elif action.type == ActionType.ALLOW:
                decision.allowed = True
            elif action.type == ActionType.SET_QOS:
                decision.qos = dict(action.params)
            elif action.type == ActionType.LIMIT_BANDWIDTH:
                decision.bandwidth = {
                    "dl_kbps": int(action.params.get("dl_kbps", 0)),
                    "ul_kbps": int(action.params.get("ul_kbps", 0)),
                }
            elif action.type == ActionType.CHARGING_RULE:
                decision.charging_rule = dict(action.params)
            elif action.type == ActionType.REDIRECT:
                decision.redirect_url = action.params.get("url")
            elif action.type == ActionType.LOG:
                message = action.params.get("message", "policy event")
                decision.audit.append(message)
