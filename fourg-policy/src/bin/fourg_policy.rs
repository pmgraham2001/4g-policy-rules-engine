use std::collections::HashMap;
use std::path::PathBuf;

use clap::Parser;
use fourg_policy::{
    load_policy_bundle, EngineConfig, PolicyEngine, RatType, SessionContext, SubscriberTier,
};
use serde_json::Value;

#[derive(Parser, Debug)]
#[command(name = "fourg-policy", about = "Evaluate 4G/LTE policy rules against a session")]
struct Args {
    #[arg(long, default_value = "policies/default.yaml")]
    policy: PathBuf,

    #[arg(long, default_value = "sub-001")]
    subscriber_id: String,

    #[arg(long, default_value = "310150123456789")]
    imsi: String,

    #[arg(long, default_value = "internet")]
    apn: String,

    #[arg(long, default_value = "LTE")]
    rat_type: String,

    #[arg(long, default_value = "postpaid")]
    tier: String,

    #[arg(long, default_value_t = 0)]
    bytes_used_monthly: i64,

    #[arg(long)]
    roaming: bool,

    #[arg(long = "tag", value_parser = parse_tag)]
    tags: Vec<(String, String)>,
}

fn parse_tag(raw: &str) -> Result<(String, String), String> {
    raw.split_once('=')
        .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
        .ok_or_else(|| format!("invalid tag '{raw}', expected key=value"))
}

fn parse_rat_type(raw: &str) -> RatType {
    match raw.to_ascii_uppercase().as_str() {
        "EUTRAN" => RatType::EUTRAN,
        "NR_NSA" => RatType::NR_NSA,
        "UNKNOWN" => RatType::UNKNOWN,
        _ => RatType::LTE,
    }
}

fn parse_tier(raw: &str) -> SubscriberTier {
    match raw.to_ascii_lowercase().as_str() {
        "prepaid" => SubscriberTier::Prepaid,
        "enterprise" => SubscriberTier::Enterprise,
        "roaming" => SubscriberTier::Roaming,
        _ => SubscriberTier::Postpaid,
    }
}

fn main() {
    let args = Args::parse();

    let bundle = load_policy_bundle(&args.policy).unwrap_or_else(|err| {
        eprintln!("failed to load policy: {err}");
        std::process::exit(1);
    });

    let engine = PolicyEngine::from_bundle(bundle, EngineConfig::default());
    let tags: HashMap<String, Value> = args
        .tags
        .into_iter()
        .map(|(key, value)| (key, Value::String(value)))
        .collect();

    let context = SessionContext {
        subscriber_id: args.subscriber_id,
        imsi: Some(args.imsi),
        imei: None,
        apn: args.apn,
        rat_type: parse_rat_type(&args.rat_type),
        subscriber_tier: parse_tier(&args.tier),
        location_mcc_mnc: None,
        roaming: args.roaming,
        bytes_used_monthly: args.bytes_used_monthly,
        session_bytes: 0,
        qci: None,
        rating_group: None,
        evaluated_at: chrono::Utc::now(),
        tags,
    };

    let decision = engine.evaluate(&context);
    println!(
        "{}",
        serde_json::to_string_pretty(&decision).expect("serialize decision")
    );
}
