use regex::RegexBuilder;
use serde_json::Value;

use crate::models::Operator;

fn coerce_numeric(value: &Value) -> Option<f64> {
    match value {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse().ok()
            }
        }
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn normalize(value: &Value) -> Value {
    match value {
        Value::String(s) => Value::String(s.to_ascii_lowercase()),
        other => other.clone(),
    }
}

fn normalized_set(values: &[Value]) -> Vec<Value> {
    values.iter().map(normalize).collect()
}

fn value_contains(set: &[Value], item: &Value) -> bool {
    let normalized_item = normalize(item);
    set.iter().any(|entry| entry == &normalized_item)
}

pub fn evaluate_condition(actual: Option<&Value>, operator: Operator, expected: &Value) -> bool {
    match operator {
        Operator::Exists => actual.is_some(),
        Operator::NotExists => actual.is_none(),
        _ => {
            let Some(actual) = actual else {
                return false;
            };

            match operator {
                Operator::Eq => normalize(actual) == normalize(expected),
                Operator::Ne => normalize(actual) != normalize(expected),
                Operator::In => expected
                    .as_array()
                    .is_some_and(|items| value_contains(&normalized_set(items), actual)),
                Operator::NotIn => expected
                    .as_array()
                    .map(|items| !value_contains(&normalized_set(items), actual))
                    .unwrap_or(true),
                Operator::Matches => {
                    let pattern = expected.as_str().unwrap_or("");
                    RegexBuilder::new(pattern)
                        .case_insensitive(true)
                        .build()
                        .ok()
                        .is_some_and(|re| re.is_match(&value_to_string(actual)))
                }
                Operator::Between => {
                    let Some(items) = expected.as_array() else {
                        return false;
                    };
                    if items.len() != 2 {
                        return false;
                    }
                    let Some(actual_num) = coerce_numeric(actual) else {
                        return false;
                    };
                    let Some(low) = coerce_numeric(&items[0]) else {
                        return false;
                    };
                    let Some(high) = coerce_numeric(&items[1]) else {
                        return false;
                    };
                    low <= actual_num && actual_num <= high
                }
                Operator::Gt | Operator::Gte | Operator::Lt | Operator::Lte => {
                    let Some(actual_num) = coerce_numeric(actual) else {
                        return false;
                    };
                    let Some(expected_num) = coerce_numeric(expected) else {
                        return false;
                    };
                    match operator {
                        Operator::Gt => actual_num > expected_num,
                        Operator::Gte => actual_num >= expected_num,
                        Operator::Lt => actual_num < expected_num,
                        Operator::Lte => actual_num <= expected_num,
                        _ => false,
                    }
                }
                Operator::Exists | Operator::NotExists => unreachable!(),
            }
        }
    }
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn eq_is_case_insensitive_for_strings() {
        assert!(evaluate_condition(
            Some(&json!("Internet")),
            Operator::Eq,
            &json!("internet")
        ));
    }

    #[test]
    fn between_matches_numeric_range() {
        assert!(evaluate_condition(
            Some(&json!(18)),
            Operator::Between,
            &json!([17, 22])
        ));
    }
}
