use std::collections::HashMap;

use fourg_policy::{
    load_policy_bundle, Action, ActionType, Condition, EngineConfig, EvaluationMode, MatchMode,
    Operator, PolicyEngine, PolicyRule, SessionContext, SubscriberTier,
};
use serde_json::json;

#[test]
fn numeric_and_membership_operators() {
    let rule = PolicyRule {
        id: "r1".to_string(),
        name: "quota".to_string(),
        description: String::new(),
        priority: 1,
        enabled: true,
        match_mode: MatchMode::All,
        conditions: vec![
            Condition {
                field: "bytes_used_monthly".to_string(),
                operator: Operator::Gte,
                value: json!(1000),
            },
            Condition {
                field: "apn".to_string(),
                operator: Operator::In,
                value: json!(["internet", "mms"]),
            },
        ],
        actions: vec![Action {
            action_type: ActionType::LimitBandwidth,
            params: HashMap::from([
                ("dl_kbps".to_string(), json!(100)),
                ("ul_kbps".to_string(), json!(50)),
            ]),
        }],
        stop_on_match: true,
    };

    let engine = PolicyEngine::new(vec![rule], EngineConfig::default(), None);
    let decision = engine.evaluate(&SessionContext {
        subscriber_id: "s1".to_string(),
        apn: "internet".to_string(),
        bytes_used_monthly: 1500,
        ..Default::default()
    });

    let bandwidth = decision.bandwidth.expect("bandwidth");
    assert_eq!(bandwidth.dl_kbps, 100);
    assert_eq!(bandwidth.ul_kbps, 50);
}

#[test]
fn any_match_mode() {
    let rule = PolicyRule {
        id: "r2".to_string(),
        name: "any".to_string(),
        description: String::new(),
        priority: 1,
        enabled: true,
        match_mode: MatchMode::Any,
        conditions: vec![
            Condition {
                field: "apn".to_string(),
                operator: Operator::Eq,
                value: json!("video"),
            },
            Condition {
                field: "roaming".to_string(),
                operator: Operator::Eq,
                value: json!(true),
            },
        ],
        actions: vec![Action {
            action_type: ActionType::Log,
            params: HashMap::from([("message".to_string(), json!("hit"))]),
        }],
        stop_on_match: true,
    };

    let engine = PolicyEngine::new(vec![rule], EngineConfig::default(), None);
    let decision = engine.evaluate(&SessionContext {
        subscriber_id: "s1".to_string(),
        apn: "internet".to_string(),
        roaming: true,
        ..Default::default()
    });

    assert!(decision.audit.iter().any(|entry| entry == "hit"));
}

#[test]
fn first_match_stops() {
    let rules = vec![
        PolicyRule {
            id: "high".to_string(),
            name: "high".to_string(),
            description: String::new(),
            priority: 1,
            enabled: true,
            match_mode: MatchMode::All,
            conditions: vec![],
            actions: vec![Action {
                action_type: ActionType::Block,
                params: HashMap::from([("reason".to_string(), json!("first"))]),
            }],
            stop_on_match: true,
        },
        PolicyRule {
            id: "low".to_string(),
            name: "low".to_string(),
            description: String::new(),
            priority: 2,
            enabled: true,
            match_mode: MatchMode::All,
            conditions: vec![],
            actions: vec![Action {
                action_type: ActionType::Allow,
                params: HashMap::new(),
            }],
            stop_on_match: true,
        },
    ];

    let engine = PolicyEngine::new(rules, EngineConfig::default(), None);
    let decision = engine.evaluate(&SessionContext {
        subscriber_id: "s1".to_string(),
        apn: "internet".to_string(),
        ..Default::default()
    });

    assert!(!decision.allowed);
    assert_eq!(decision.matched_rules.len(), 1);
}

#[test]
fn accumulate_mode() {
    let rules = vec![
        PolicyRule {
            id: "a".to_string(),
            name: "a".to_string(),
            description: String::new(),
            priority: 1,
            enabled: true,
            match_mode: MatchMode::All,
            conditions: vec![],
            actions: vec![Action {
                action_type: ActionType::Log,
                params: HashMap::from([("message".to_string(), json!("one"))]),
            }],
            stop_on_match: false,
        },
        PolicyRule {
            id: "b".to_string(),
            name: "b".to_string(),
            description: String::new(),
            priority: 2,
            enabled: true,
            match_mode: MatchMode::All,
            conditions: vec![],
            actions: vec![Action {
                action_type: ActionType::Log,
                params: HashMap::from([("message".to_string(), json!("two"))]),
            }],
            stop_on_match: false,
        },
    ];

    let engine = PolicyEngine::new(
        rules,
        EngineConfig {
            evaluation_mode: EvaluationMode::Accumulate,
            default_allow: true,
        },
        None,
    );
    let decision = engine.evaluate(&SessionContext {
        subscriber_id: "s1".to_string(),
        apn: "internet".to_string(),
        ..Default::default()
    });

    assert_eq!(decision.matched_rules.len(), 2);
}

#[test]
fn default_policy_bundle() {
    let bundle = load_policy_bundle("../policies/default.yaml").expect("load bundle");
    let engine = PolicyEngine::from_bundle(bundle, EngineConfig::default());
    let decision = engine.evaluate(&SessionContext {
        subscriber_id: "s1".to_string(),
        apn: "enterprise".to_string(),
        subscriber_tier: SubscriberTier::Enterprise,
        ..Default::default()
    });

    let qos = decision.qos.expect("qos");
    assert_eq!(qos.get("qci").and_then(|value| value.as_i64()), Some(6));
}

#[test]
fn roaming_block_rule() {
    let bundle = load_policy_bundle("../policies/default.yaml").expect("load bundle");
    let engine = PolicyEngine::from_bundle(bundle, EngineConfig::default());
    let decision = engine.evaluate(&SessionContext {
        subscriber_id: "s1".to_string(),
        apn: "internet".to_string(),
        subscriber_tier: SubscriberTier::Prepaid,
        roaming: true,
        location_mcc_mnc: Some("46000".to_string()),
        ..Default::default()
    });

    assert!(!decision.allowed);
    assert!(decision.block_reason.is_some());
}

#[test]
fn custom_tag_condition() {
    let rule = PolicyRule {
        id: "tag-rule".to_string(),
        name: "tag".to_string(),
        description: String::new(),
        priority: 1,
        enabled: true,
        match_mode: MatchMode::All,
        conditions: vec![Condition {
            field: "account_status".to_string(),
            operator: Operator::Eq,
            value: json!("suspended"),
        }],
        actions: vec![Action {
            action_type: ActionType::Redirect,
            params: HashMap::from([(
                "url".to_string(),
                json!("https://pay.example.com"),
            )]),
        }],
        stop_on_match: true,
    };

    let engine = PolicyEngine::new(vec![rule], EngineConfig::default(), None);
    let decision = engine.evaluate(&SessionContext {
        subscriber_id: "s1".to_string(),
        apn: "internet".to_string(),
        tags: HashMap::from([("account_status".to_string(), json!("suspended"))]),
        ..Default::default()
    });

    assert_eq!(
        decision.redirect_url.as_deref(),
        Some("https://pay.example.com")
    );
}
