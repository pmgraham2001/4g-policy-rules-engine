use fourg_policy::engine::PolicyEngine;
use fourg_policy::loader::load_policy_bundle;
use fourg_policy::models::{EngineConfig, SessionContext, SubscriberTier};
use fourg_policy::nl::compile;

#[test]
fn compiles_default_natural_language_bundle() {
    let source = include_str!("../../policies/nl/default.txt");
    let bundle = compile(source, &Default::default()).expect("compile nl bundle");
    assert_eq!(bundle.rules.len(), 6);
}

#[test]
fn compiled_default_matches_yaml_engine_behavior() {
    let source = include_str!("../../policies/nl/default.txt");
    let compiled = compile(source, &Default::default()).expect("compile nl bundle");
    let yaml = load_policy_bundle("../policies/default.yaml").expect("load yaml");

    let compiled_engine = PolicyEngine::from_bundle(compiled, EngineConfig::default());
    let yaml_engine = PolicyEngine::from_bundle(yaml, EngineConfig::default());

    let enterprise = SessionContext {
        subscriber_id: "s1".into(),
        apn: "enterprise".into(),
        subscriber_tier: SubscriberTier::Enterprise,
        ..Default::default()
    };
    assert_eq!(
        compiled_engine.evaluate(&enterprise).qos,
        yaml_engine.evaluate(&enterprise).qos
    );

    let roaming = SessionContext {
        subscriber_id: "s1".into(),
        apn: "internet".into(),
        subscriber_tier: SubscriberTier::Prepaid,
        roaming: true,
        location_mcc_mnc: Some("46000".into()),
        ..Default::default()
    };
    assert_eq!(
        compiled_engine.evaluate(&roaming).allowed,
        yaml_engine.evaluate(&roaming).allowed
    );
}

#[test]
fn compiles_cli_output_file() {
    let source = include_str!("../../policies/nl/default.txt");
    let bundle = compile(source, &Default::default()).expect("compile");
    let yaml = serde_yaml::to_string(&bundle).expect("serialize");
    let reparsed: fourg_policy::PolicyBundle = serde_yaml::from_str(&yaml).expect("parse yaml");
    assert_eq!(reparsed.rules.len(), 6);
}
