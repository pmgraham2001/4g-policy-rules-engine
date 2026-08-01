use std::fs;
use std::path::Path;

use thiserror::Error;

use crate::models::{PolicyBundle, PolicyRule};

#[derive(Debug, Error)]
pub enum LoaderError {
    #[error("failed to read policy file: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse policy file: {0}")]
    Parse(String),
}

pub fn load_policy_bundle(path: impl AsRef<Path>) -> Result<PolicyBundle, LoaderError> {
    let path = path.as_ref();
    let text = fs::read_to_string(path)?;

    let bundle = if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
    {
        serde_yaml::from_str(&text).map_err(|err| LoaderError::Parse(err.to_string()))?
    } else {
        serde_json::from_str(&text).map_err(|err| LoaderError::Parse(err.to_string()))?
    };

    Ok(bundle)
}

pub fn load_rules(path: impl AsRef<Path>) -> Result<Vec<PolicyRule>, LoaderError> {
    Ok(load_policy_bundle(path)?.rules)
}
