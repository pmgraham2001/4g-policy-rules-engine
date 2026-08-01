use std::collections::HashMap;

use chrono::{DateTime, Datelike, Timelike, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
    #[serde(rename = "in")]
    In,
    NotIn,
    Matches,
    Between,
    Exists,
    NotExists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchMode {
    #[default]
    All,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[allow(non_camel_case_types)]
pub enum RatType {
    #[default]
    LTE,
    EUTRAN,
    NR_NSA,
    UNKNOWN,
}

impl RatType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LTE => "LTE",
            Self::EUTRAN => "EUTRAN",
            Self::NR_NSA => "NR_NSA",
            Self::UNKNOWN => "UNKNOWN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriberTier {
    Prepaid,
    #[default]
    Postpaid,
    Enterprise,
    Roaming,
}

impl SubscriberTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Prepaid => "prepaid",
            Self::Postpaid => "postpaid",
            Self::Enterprise => "enterprise",
            Self::Roaming => "roaming",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub field: String,
    pub operator: Operator,
    #[serde(default)]
    pub value: Value,
}

impl Condition {
    pub fn normalized_field(&self) -> String {
        self.field.trim().to_ascii_lowercase()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionType {
    SetQos,
    LimitBandwidth,
    Block,
    Redirect,
    ChargingRule,
    Allow,
    Log,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    #[serde(rename = "type")]
    pub action_type: ActionType,
    #[serde(default)]
    pub params: HashMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyRule {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_priority")]
    pub priority: i32,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub match_mode: MatchMode,
    #[serde(default)]
    pub conditions: Vec<Condition>,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default = "default_true")]
    pub stop_on_match: bool,
}

fn default_priority() -> i32 {
    100
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionContext {
    pub subscriber_id: String,
    #[serde(default)]
    pub imsi: Option<String>,
    #[serde(default)]
    pub imei: Option<String>,
    pub apn: String,
    #[serde(default)]
    pub rat_type: RatType,
    #[serde(default)]
    pub subscriber_tier: SubscriberTier,
    #[serde(default)]
    pub location_mcc_mnc: Option<String>,
    #[serde(default)]
    pub roaming: bool,
    #[serde(default)]
    pub bytes_used_monthly: i64,
    #[serde(default)]
    pub session_bytes: i64,
    #[serde(default)]
    pub qci: Option<i32>,
    #[serde(default)]
    pub rating_group: Option<i32>,
    #[serde(default = "default_evaluated_at")]
    pub evaluated_at: DateTime<Utc>,
    #[serde(default)]
    pub tags: HashMap<String, Value>,
}

fn default_evaluated_at() -> DateTime<Utc> {
    Utc::now()
}

impl Default for SessionContext {
    fn default() -> Self {
        Self {
            subscriber_id: String::new(),
            imsi: None,
            imei: None,
            apn: String::new(),
            rat_type: RatType::default(),
            subscriber_tier: SubscriberTier::default(),
            location_mcc_mnc: None,
            roaming: false,
            bytes_used_monthly: 0,
            session_bytes: 0,
            qci: None,
            rating_group: None,
            evaluated_at: Utc::now(),
            tags: HashMap::new(),
        }
    }
}

impl SessionContext {
    pub fn get_field(&self, name: &str) -> Option<Value> {
        let key = name.trim().to_ascii_lowercase();

        if let Some(tag) = self.tags.get(&key) {
            return Some(tag.clone());
        }

        match key.as_str() {
            "hour_of_day" => Some(Value::from(self.evaluated_at.hour() as i64)),
            "day_of_week" => Some(Value::from(self.evaluated_at.weekday().num_days_from_monday() as i64)),
            "apn" => Some(Value::from(self.apn.to_ascii_lowercase())),
            "rat_type" => Some(Value::from(self.rat_type.as_str())),
            "subscriber_tier" => Some(Value::from(self.subscriber_tier.as_str())),
            "subscriber_id" => Some(Value::from(self.subscriber_id.clone())),
            "imsi" => self.imsi.as_ref().map(|v| Value::from(v.clone())),
            "imei" => self.imei.as_ref().map(|v| Value::from(v.clone())),
            "location_mcc_mnc" => self
                .location_mcc_mnc
                .as_ref()
                .map(|v| Value::from(v.clone())),
            "roaming" => Some(Value::from(self.roaming)),
            "bytes_used_monthly" => Some(Value::from(self.bytes_used_monthly)),
            "session_bytes" => Some(Value::from(self.session_bytes)),
            "qci" => self.qci.map(|v| Value::from(v)),
            "rating_group" => self.rating_group.map(|v| Value::from(v)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchedRule {
    pub rule_id: String,
    pub rule_name: String,
    pub priority: i32,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BandwidthLimit {
    pub dl_kbps: i64,
    pub ul_kbps: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyDecision {
    #[serde(default = "default_true")]
    pub allowed: bool,
    #[serde(default)]
    pub matched_rules: Vec<MatchedRule>,
    #[serde(default)]
    pub merged_actions: Vec<Action>,
    #[serde(default)]
    pub qos: Option<HashMap<String, Value>>,
    #[serde(default)]
    pub bandwidth: Option<BandwidthLimit>,
    #[serde(default)]
    pub charging_rule: Option<HashMap<String, Value>>,
    #[serde(default)]
    pub redirect_url: Option<String>,
    #[serde(default)]
    pub block_reason: Option<String>,
    #[serde(default)]
    pub audit: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyBundle {
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub default_action: Option<Action>,
    #[serde(default)]
    pub rules: Vec<PolicyRule>,
}

fn default_version() -> String {
    "1.0".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvaluationMode {
    #[default]
    FirstMatch,
    Accumulate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineConfig {
    #[serde(default)]
    pub evaluation_mode: EvaluationMode,
    #[serde(default = "default_true")]
    pub default_allow: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            evaluation_mode: EvaluationMode::FirstMatch,
            default_allow: true,
        }
    }
}
