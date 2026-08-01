use crate::models::{
    Action, ActionType, BandwidthLimit, EngineConfig, EvaluationMode, MatchMode, MatchedRule,
    PolicyBundle, PolicyDecision, PolicyRule, SessionContext,
};
use crate::operators::evaluate_condition;

pub struct PolicyEngine {
    pub config: EngineConfig,
    pub default_action: Option<Action>,
    pub rules: Vec<PolicyRule>,
}

impl PolicyEngine {
    pub fn new(
        rules: Vec<PolicyRule>,
        config: EngineConfig,
        default_action: Option<Action>,
    ) -> Self {
        let mut rules = rules;
        rules.sort_by_key(|rule| rule.priority);
        Self {
            config,
            default_action,
            rules,
        }
    }

    pub fn from_bundle(bundle: PolicyBundle, config: EngineConfig) -> Self {
        Self::new(bundle.rules, config, bundle.default_action)
    }

    pub fn add_rule(&mut self, rule: PolicyRule) {
        self.rules.push(rule);
        self.rules.sort_by_key(|rule| rule.priority);
    }

    pub fn evaluate(&self, context: &SessionContext) -> PolicyDecision {
        let mut decision = PolicyDecision {
            allowed: self.config.default_allow,
            matched_rules: Vec::new(),
            merged_actions: Vec::new(),
            qos: None,
            bandwidth: None,
            charging_rule: None,
            redirect_url: None,
            block_reason: None,
            audit: Vec::new(),
        };

        let mut matched = Vec::new();

        for rule in &self.rules {
            if !rule.enabled {
                continue;
            }
            if !self.rule_matches(rule, context) {
                continue;
            }

            matched.push(MatchedRule {
                rule_id: rule.id.clone(),
                rule_name: rule.name.clone(),
                priority: rule.priority,
                actions: rule.actions.clone(),
            });
            decision
                .audit
                .push(format!("matched rule '{}' ({})", rule.id, rule.name));

            if self.config.evaluation_mode == EvaluationMode::FirstMatch && rule.stop_on_match {
                break;
            }
        }

        if matched.is_empty() {
            if let Some(default_action) = &self.default_action {
                matched.push(MatchedRule {
                    rule_id: "default".to_string(),
                    rule_name: "default".to_string(),
                    priority: 9999,
                    actions: vec![default_action.clone()],
                });
                decision.audit.push("applied default action".to_string());
            }
        }

        decision.merged_actions = matched
            .iter()
            .flat_map(|item| item.actions.clone())
            .collect();
        decision.matched_rules = matched;
        Self::apply_actions(&mut decision);
        decision
    }

    fn rule_matches(&self, rule: &PolicyRule, context: &SessionContext) -> bool {
        if rule.conditions.is_empty() {
            return true;
        }

        let results: Vec<bool> = rule
            .conditions
            .iter()
            .map(|condition| {
                let actual = context.get_field(&condition.normalized_field());
                evaluate_condition(
                    actual.as_ref(),
                    condition.operator,
                    &condition.value,
                )
            })
            .collect();

        match rule.match_mode {
            MatchMode::Any => results.iter().any(|result| *result),
            MatchMode::All => results.iter().all(|result| *result),
        }
    }

    fn apply_actions(decision: &mut PolicyDecision) {
        for action in &decision.merged_actions.clone() {
            match action.action_type {
                ActionType::Block => {
                    decision.allowed = false;
                    decision.block_reason = action
                        .params
                        .get("reason")
                        .and_then(|value| value.as_str())
                        .map(str::to_string)
                        .or_else(|| Some("blocked by policy".to_string()));
                }
                ActionType::Allow => decision.allowed = true,
                ActionType::SetQos => decision.qos = Some(action.params.clone()),
                ActionType::LimitBandwidth => {
                    decision.bandwidth = Some(BandwidthLimit {
                        dl_kbps: param_as_i64(&action.params, "dl_kbps"),
                        ul_kbps: param_as_i64(&action.params, "ul_kbps"),
                    });
                }
                ActionType::ChargingRule => decision.charging_rule = Some(action.params.clone()),
                ActionType::Redirect => {
                    decision.redirect_url = action
                        .params
                        .get("url")
                        .and_then(|value| value.as_str())
                        .map(str::to_string);
                }
                ActionType::Log => {
                    let message = action
                        .params
                        .get("message")
                        .and_then(|value| value.as_str())
                        .unwrap_or("policy event");
                    decision.audit.push(message.to_string());
                }
            }
        }
    }
}

fn param_as_i64(params: &std::collections::HashMap<String, serde_json::Value>, key: &str) -> i64 {
    params
        .get(key)
        .and_then(|value| value.as_i64())
        .unwrap_or(0)
}
