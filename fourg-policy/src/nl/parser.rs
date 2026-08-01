use std::collections::HashMap;

use regex::Regex;
use serde_json::{json, Value};
use thiserror::Error;

use crate::models::{
    Action, ActionType, Condition, MatchMode, Operator, PolicyBundle, PolicyRule,
};

#[derive(Debug, Error)]
pub enum CompileError {
    #[error("line {line}: {message}")]
    Line { line: usize, message: String },
    #[error("{message}")]
    General { message: String },
}

#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub bundle_name: Option<String>,
    pub bundle_version: Option<String>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            bundle_name: None,
            bundle_version: None,
        }
    }
}

pub fn compile(source: &str, options: &CompileOptions) -> Result<PolicyBundle, CompileError> {
    let mut bundle_name = options.bundle_name.clone();
    let mut bundle_version = options.bundle_version.clone().unwrap_or_else(|| "1.0".into());
    let mut default_action: Option<Action> = None;
    let mut rules = Vec::new();

    let mut current_rule: Option<PartialRule> = None;
    let mut description_lines: Vec<String> = Vec::new();

    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }

        let lower = line.to_ascii_lowercase();

        if lower.starts_with("bundle:") {
            bundle_name = Some(parse_value_after_colon(line)?.trim().trim_matches('"').to_string());
            continue;
        }
        if lower.starts_with("version:") {
            bundle_version = parse_value_after_colon(line)?.trim().to_string();
            continue;
        }
        if lower.starts_with("default:") {
            default_action = Some(parse_default_action(line)?);
            continue;
        }
        if lower.starts_with("description:") {
            description_lines.push(parse_value_after_colon(line)?.trim().to_string());
            continue;
        }
        if lower.starts_with("rule ") {
            if let Some(rule) = current_rule.take() {
                rules.push(finalize_rule(rule, &description_lines)?);
                description_lines.clear();
            }
            current_rule = Some(parse_rule_header(line, line_no)?);
            continue;
        }
        if lower == "end" {
            let Some(rule) = current_rule.take() else {
                return Err(line_error(line_no, "unexpected END without a RULE"));
            };
            rules.push(finalize_rule(rule, &description_lines)?);
            description_lines.clear();
            continue;
        }

        let Some(rule) = current_rule.as_mut() else {
            return Err(line_error(
                line_no,
                "expected RULE, bundle metadata, or DEFAULT before this line",
            ));
        };

        if lower.starts_with("when ") {
            let when_body = line[4..].trim();
            let (match_mode, conditions) = parse_when_clause(when_body, line_no)?;
            rule.match_mode = match_mode;
            rule.conditions.extend(conditions);
            continue;
        }
        if lower.starts_with("then ") {
            rule.actions.push(parse_action_line(&line[4..], line_no)?);
            continue;
        }

        return Err(line_error(line_no, format!("unrecognized statement: {line}")));
    }

    if let Some(rule) = current_rule.take() {
        rules.push(finalize_rule(rule, &description_lines)?);
    }

    let name = bundle_name.ok_or_else(|| CompileError::General {
        message: "bundle name is required (use `bundle: <name>`)".into(),
    })?;

    Ok(PolicyBundle {
        name,
        version: bundle_version,
        default_action,
        rules,
    })
}

#[derive(Debug, Clone)]
struct PartialRule {
    id: String,
    name: String,
    priority: i32,
    match_mode: MatchMode,
    conditions: Vec<Condition>,
    actions: Vec<Action>,
}

fn finalize_rule(
    rule: PartialRule,
    descriptions: &[String],
) -> Result<PolicyRule, CompileError> {
    if rule.actions.is_empty() {
        return Err(CompileError::General {
            message: format!("rule '{}' must contain at least one THEN action", rule.id),
        });
    }

    Ok(PolicyRule {
        id: rule.id,
        name: rule.name,
        description: descriptions.join(" "),
        priority: rule.priority,
        enabled: true,
        match_mode: rule.match_mode,
        conditions: rule.conditions,
        actions: rule.actions,
        stop_on_match: true,
    })
}

fn parse_rule_header(line: &str, line_no: usize) -> Result<PartialRule, CompileError> {
    let re = Regex::new(
        r#"^rule\s+([a-z0-9_-]+)\s+"([^"]+)"(?:\s+priority\s+(\d+))?(?:\s+match\s+(all|any))?$"#,
    )
    .expect("valid regex");

    let lower_line = line.to_ascii_lowercase();
    let caps = re
        .captures(&lower_line)
        .ok_or_else(|| line_error(line_no, "invalid RULE header; expected: rule <id> \"name\" [priority N] [match all|any]"))?;

    let id = caps.get(1).expect("id").as_str().to_string();
    let name = extract_quoted_name(line).ok_or_else(|| {
        line_error(line_no, "RULE header must include a quoted rule name")
    })?;
    let priority = caps
        .get(3)
        .map(|m| m.as_str().parse::<i32>())
        .transpose()
        .map_err(|_| line_error(line_no, "priority must be an integer"))?
        .unwrap_or(100);
    let match_mode = match caps.get(4).map(|m| m.as_str()) {
        Some("any") => MatchMode::Any,
        _ => MatchMode::All,
    };

    Ok(PartialRule {
        id,
        name,
        priority,
        match_mode,
        conditions: Vec::new(),
        actions: Vec::new(),
    })
}

fn extract_quoted_name(line: &str) -> Option<String> {
    let start = line.find('"')? + 1;
    let end = line[start..].find('"')? + start;
    Some(line[start..end].to_string())
}

fn parse_when_clause(
    body: &str,
    line_no: usize,
) -> Result<(MatchMode, Vec<Condition>), CompileError> {
    let match_mode = if body.to_ascii_lowercase().contains(" or ") {
        MatchMode::Any
    } else {
        MatchMode::All
    };

    let parts = split_condition_clauses(body);

    if parts.is_empty() {
        return Err(line_error(line_no, "WHEN clause must contain at least one condition"));
    }

    parts
        .iter()
        .map(|part| parse_condition(part, line_no))
        .collect::<Result<Vec<_>, _>>()
        .map(|conditions| (match_mode, conditions))
}

fn split_condition_clauses(body: &str) -> Vec<String> {
    let between_re = Regex::new(r"(?i)\bbetween\s+\d+\s+and\s+\d+\b").expect("valid regex");
    let mut protected = body.to_string();
    let mut placeholders: Vec<(String, String)> = Vec::new();

    for (index, matched) in between_re.find_iter(body).enumerate() {
        let placeholder = format!("__between_{index}__");
        placeholders.push((placeholder.clone(), matched.as_str().to_string()));
        protected = protected.replace(matched.as_str(), &placeholder);
    }

    let splitter = Regex::new(r"(?i)\s+(?:and|or)\s+").expect("valid regex");
    splitter
        .split(&protected)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut restored = part.to_string();
            for (placeholder, original) in &placeholders {
                restored = restored.replace(placeholder, original);
            }
            restored
        })
        .collect()
}

fn parse_condition(text: &str, line_no: usize) -> Result<Condition, CompileError> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();

    if lower == "roaming" || lower == "is roaming" {
        return Ok(condition("roaming", Operator::Eq, json!(true)));
    }
    if lower == "not roaming" {
        return Ok(condition("roaming", Operator::Eq, json!(false)));
    }

    if let Some(rest) = lower.strip_prefix("subscriber is ") {
        return Ok(condition(
            "subscriber_tier",
            Operator::Eq,
            json!(normalize_tier(rest.trim())),
        ));
    }
    if let Some(rest) = lower.strip_prefix("subscriber is not ") {
        return Ok(condition(
            "subscriber_tier",
            Operator::Ne,
            json!(normalize_tier(rest.trim())),
        ));
    }

    if let Some(rest) = lower.strip_prefix("apn is ") {
        return Ok(condition("apn", Operator::Eq, json!(rest.trim())));
    }
    if let Some(rest) = lower.strip_prefix("apn is not ") {
        return Ok(condition("apn", Operator::Ne, json!(rest.trim())));
    }

    if let Some(caps) = Regex::new(r#"^apn in \((.+)\)$"#)
        .expect("valid regex")
        .captures(&lower)
    {
        return Ok(condition(
            "apn",
            Operator::In,
            json!(parse_list_values(caps.get(1).expect("list").as_str())),
        ));
    }

    if let Some(caps) = Regex::new(r#"^plmn in \((.+)\)$"#)
        .expect("valid regex")
        .captures(&lower)
    {
        return Ok(condition(
            "location_mcc_mnc",
            Operator::In,
            json!(parse_list_values(caps.get(1).expect("list").as_str())),
        ));
    }

    if let Some(caps) = Regex::new(r#"^(.+?) is "(.*)"$"#)
        .expect("valid regex")
        .captures(text)
    {
        return Ok(condition(
            normalize_field(caps.get(1).expect("field").as_str()),
            Operator::Eq,
            json!(caps.get(2).expect("value").as_str()),
        ));
    }

    if let Some(caps) = Regex::new(r#"^(.+?) is ([^"\s].*)$"#)
        .expect("valid regex")
        .captures(&lower)
    {
        let field = normalize_field(caps.get(1).expect("field").as_str());
        let value_text = caps.get(2).expect("value").as_str();
        return Ok(condition(field, Operator::Eq, parse_scalar(value_text)?));
    }

    if let Some(caps) = Regex::new(r#"^(.+?) between (\d+) and (\d+)$"#)
        .expect("valid regex")
        .captures(&lower)
    {
        return Ok(condition(
            normalize_field(caps.get(1).expect("field").as_str()),
            Operator::Between,
            json!([
                caps.get(2).expect("low").as_str().parse::<i64>().map_err(|_| {
                    line_error(line_no, "between lower bound must be numeric")
                })?,
                caps.get(3).expect("high").as_str().parse::<i64>().map_err(|_| {
                    line_error(line_no, "between upper bound must be numeric")
                })?,
            ]),
        ));
    }

    for (pattern, op) in [
        (r#"^(.+?) >= (.+)$"#, Operator::Gte),
        (r#"^(.+?) > (.+)$"#, Operator::Gt),
        (r#"^(.+?) <= (.+)$"#, Operator::Lte),
        (r#"^(.+?) < (.+)$"#, Operator::Lt),
    ] {
        if let Some(caps) = Regex::new(pattern)
            .expect("valid regex")
            .captures(&lower)
        {
            let field = normalize_field(caps.get(1).expect("field").as_str());
            let value = parse_data_amount(caps.get(2).expect("value").as_str())
                .or_else(|| parse_scalar(caps.get(2).expect("value").as_str()).ok())
                .ok_or_else(|| line_error(line_no, format!("invalid numeric value in `{text}`")))?;
            return Ok(condition(field, op, value));
        }
    }

    if lower.ends_with(" exists") {
        let field = normalize_field(lower.trim_end_matches(" exists"));
        return Ok(condition(field, Operator::Exists, Value::Null));
    }

    Err(line_error(
        line_no,
        format!("unsupported condition syntax: {text}"),
    ))
}

fn parse_action_line(body: &str, line_no: usize) -> Result<Action, CompileError> {
    let lower = body.trim().to_ascii_lowercase();

    if lower.starts_with("block") {
        let reason = extract_quoted_after_keyword(body, "reason")
            .unwrap_or_else(|| "blocked by policy".to_string());
        return Ok(action(
            ActionType::Block,
            HashMap::from([("reason".into(), json!(reason))]),
        ));
    }
    if lower == "allow" {
        return Ok(action(ActionType::Allow, HashMap::new()));
    }
    if lower.starts_with("redirect to ") {
        let url = extract_quoted_value(body)
            .ok_or_else(|| line_error(line_no, "redirect requires a quoted URL"))?;
        return Ok(action(
            ActionType::Redirect,
            HashMap::from([("url".into(), json!(url))]),
        ));
    }
    if lower.starts_with("log ") {
        let message = extract_quoted_value(body)
            .ok_or_else(|| line_error(line_no, "log requires a quoted message"))?;
        return Ok(action(
            ActionType::Log,
            HashMap::from([("message".into(), json!(message))]),
        ));
    }
    if lower.starts_with("limit bandwidth ") {
        return parse_limit_bandwidth(body, line_no);
    }
    if lower.starts_with("throttle to ") {
        return parse_throttle_alias(body, line_no);
    }
    if lower.starts_with("set qos ") {
        return parse_set_qos(body, line_no);
    }
    if lower.starts_with("charge ") {
        return parse_charge(body, line_no);
    }

    Err(line_error(line_no, format!("unsupported action syntax: {body}")))
}

fn parse_default_action(line: &str) -> Result<Action, CompileError> {
    let body = line.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
    let lower = body.to_ascii_lowercase();
    if lower.starts_with("allow") {
        let reason = extract_quoted_after_keyword(body, "reason")
            .unwrap_or_else(|| "default allow".to_string());
        return Ok(action(
            ActionType::Allow,
            HashMap::from([("reason".into(), json!(reason))]),
        ));
    }
    Err(CompileError::General {
        message: format!("unsupported DEFAULT action: {body}"),
    })
}

fn parse_limit_bandwidth(body: &str, line_no: usize) -> Result<Action, CompileError> {
    let re = Regex::new(r#"dl\s+(\d+)\s*kbps\s+ul\s+(\d+)\s*kbps"#).expect("valid regex");
    let lower_body = body.to_ascii_lowercase();
    let caps = re
        .captures(&lower_body)
        .ok_or_else(|| line_error(line_no, "expected: limit bandwidth dl <n> kbps ul <n> kbps"))?;
    Ok(action(
        ActionType::LimitBandwidth,
        HashMap::from([
            (
                "dl_kbps".into(),
                json!(caps.get(1).expect("dl").as_str().parse::<i64>().unwrap_or(0)),
            ),
            (
                "ul_kbps".into(),
                json!(caps.get(2).expect("ul").as_str().parse::<i64>().unwrap_or(0)),
            ),
        ]),
    ))
}

fn parse_throttle_alias(body: &str, line_no: usize) -> Result<Action, CompileError> {
    let re = Regex::new(r#"(\d+)\s*kbps\s+down\s+and\s+(\d+)\s*kbps\s+up"#).expect("valid regex");
    let lower_body = body.to_ascii_lowercase();
    let caps = re
        .captures(&lower_body)
        .ok_or_else(|| {
            line_error(line_no, "expected: throttle to <n> kbps down and <n> kbps up")
        })?;
    Ok(action(
        ActionType::LimitBandwidth,
        HashMap::from([
            (
                "dl_kbps".into(),
                json!(caps.get(1).expect("dl").as_str().parse::<i64>().unwrap_or(0)),
            ),
            (
                "ul_kbps".into(),
                json!(caps.get(2).expect("ul").as_str().parse::<i64>().unwrap_or(0)),
            ),
        ]),
    ))
}

fn parse_set_qos(body: &str, line_no: usize) -> Result<Action, CompileError> {
    let lower = body.to_ascii_lowercase();
    let qci = Regex::new(r"qci\s+(\d+)")
        .expect("valid regex")
        .captures(&lower)
        .and_then(|c| c.get(1))
        .ok_or_else(|| line_error(line_no, "set qos requires qci <n>"))?;
    let arp = Regex::new(r"arp\s+(\d+)")
        .expect("valid regex")
        .captures(&lower)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok());
    let gbr_dl = Regex::new(r"gbr\s+dl\s+(\d+)\s*kbps")
        .expect("valid regex")
        .captures(&lower)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok());
    let gbr_ul = Regex::new(r"ul\s+(\d+)\s*kbps")
        .expect("valid regex")
        .captures(&lower)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok());

    let mut params = HashMap::from([(
        "qci".into(),
        json!(qci.as_str().parse::<i64>().unwrap_or(0)),
    )]);
    if let Some(arp) = arp {
        params.insert("arp".into(), json!(arp));
    }
    if let Some(gbr_dl) = gbr_dl {
        params.insert("gbr_dl_kbps".into(), json!(gbr_dl));
    }
    if let Some(gbr_ul) = gbr_ul {
        params.insert("gbr_ul_kbps".into(), json!(gbr_ul));
    }

    Ok(action(ActionType::SetQos, params))
}

fn parse_charge(body: &str, line_no: usize) -> Result<Action, CompileError> {
    let lower = body.to_ascii_lowercase();
    let rating_group = Regex::new(r"rating group\s+(\d+)")
        .expect("valid regex")
        .captures(&lower)
        .and_then(|c| c.get(1))
        .ok_or_else(|| line_error(line_no, "charge requires rating group <n>"))?;
    let service = Regex::new(r"service\s+([a-z0-9_-]+)")
        .expect("valid regex")
        .captures(&lower)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string());

    let mut params = HashMap::from([(
        "rating_group".into(),
        json!(rating_group.as_str().parse::<i64>().unwrap_or(0)),
    )]);
    if let Some(service) = service {
        params.insert("service_id".into(), json!(service));
    }
    Ok(action(ActionType::ChargingRule, params))
}

fn parse_list_values(raw: &str) -> Vec<Value> {
    raw.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| json!(item.trim_matches('"')))
        .collect()
}

fn parse_data_amount(raw: &str) -> Option<Value> {
    let lower = raw.trim().to_ascii_lowercase();
    let re = Regex::new(r"^(\d+(?:\.\d+)?)\s*(gb|mb|kb|b)?$").expect("valid regex");
    let caps = re.captures(&lower)?;
    let amount: f64 = caps.get(1)?.as_str().parse().ok()?;
    let unit = caps.get(2).map(|m| m.as_str()).unwrap_or("b");
    let bytes = match unit {
        "gb" => (amount * 1_073_741_824.0) as i64,
        "mb" => (amount * 1_048_576.0) as i64,
        "kb" => (amount * 1024.0) as i64,
        _ => amount as i64,
    };
    Some(json!(bytes))
}

fn parse_scalar(raw: &str) -> Result<Value, CompileError> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower == "true" {
        return Ok(json!(true));
    }
    if lower == "false" {
        return Ok(json!(false));
    }
    if let Some(value) = parse_data_amount(raw) {
        return Ok(value);
    }
    if let Ok(value) = lower.parse::<i64>() {
        return Ok(json!(value));
    }
    Ok(json!(raw.trim()))
}

fn normalize_field(field: &str) -> String {
    match field.trim().to_ascii_lowercase().as_str() {
        "subscriber" | "tier" | "subscriber_tier" => "subscriber_tier".into(),
        "plmn" | "location" | "location_mcc_mnc" => "location_mcc_mnc".into(),
        "quota" | "monthly usage" | "bytes_used_monthly" => "bytes_used_monthly".into(),
        "hour" | "hour_of_day" => "hour_of_day".into(),
        "account status" | "account_status" => "account_status".into(),
        other => other.replace(' ', "_"),
    }
}

fn normalize_tier(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "prepaid" => "prepaid".into(),
        "postpaid" => "postpaid".into(),
        "enterprise" => "enterprise".into(),
        "roaming" => "roaming".into(),
        other => other.to_string(),
    }
}

fn condition(field: impl Into<String>, operator: Operator, value: Value) -> Condition {
    Condition {
        field: field.into(),
        operator,
        value,
    }
}

fn action(action_type: ActionType, params: HashMap<String, Value>) -> Action {
    Action {
        action_type,
        params,
    }
}

fn parse_value_after_colon(line: &str) -> Result<String, CompileError> {
    line.split_once(':')
        .map(|(_, value)| value.trim().to_string())
        .ok_or_else(|| CompileError::General {
            message: format!("expected ':' in line `{line}`"),
        })
}

fn strip_comment(line: &str) -> &str {
    line.split('#').next().unwrap_or(line)
}

fn extract_quoted_value(text: &str) -> Option<String> {
    let start = text.find('"')? + 1;
    let end = text[start..].find('"')? + start;
    Some(text[start..end].to_string())
}

fn extract_quoted_after_keyword(text: &str, keyword: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let idx = lower.find(keyword)?;
    extract_quoted_value(&text[idx + keyword.len()..])
}

fn line_error(line: usize, message: impl Into<String>) -> CompileError {
    CompileError::Line {
        line,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
bundle: sample
version: 1.0
default: allow reason "default allow"

rule block-roaming "Block roaming" priority 10
when subscriber is prepaid and roaming and plmn in (46000, 46001)
then block reason "roaming blocked"
end
"#;

    #[test]
    fn compiles_simple_rule() {
        let bundle = compile(SAMPLE, &CompileOptions::default()).expect("compile");
        assert_eq!(bundle.name, "sample");
        assert_eq!(bundle.rules.len(), 1);
        assert_eq!(bundle.rules[0].conditions.len(), 3);
    }

    #[test]
    fn compiles_quota_condition() {
        let source = r#"
bundle: fup
rule prepaid-fup "Prepaid FUP" priority 30
when subscriber is prepaid and quota >= 5 gb
then throttle to 512 kbps down and 128 kbps up
end
"#;
        let bundle = compile(source, &CompileOptions::default()).expect("compile");
        assert_eq!(
            bundle.rules[0].conditions[1].value,
            json!(5_368_709_120_i64)
        );
    }
}
