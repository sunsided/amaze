//! Settings as URL query strings: `seed=7&w=80&h=50&min-leaf=8`.

use super::{Generator, ParamKind, Settings, Value};
use crate::prelude_alloc::*;
use core::fmt;

/// Why a query string could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryError {
    /// A key is neither `seed`, `w`, `h` nor a parameter id of the generator.
    UnknownKey(String),
    /// The value of the named key does not parse as that key's type.
    BadValue(String),
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownKey(key) => write!(f, "unknown setting `{key}`"),
            Self::BadValue(key) => write!(f, "the value of `{key}` is not valid"),
        }
    }
}

impl core::error::Error for QueryError {}

impl Generator {
    /// Returns `settings` as a query string: seed, width (`w`) and height (`h`), then one
    /// `id=value` pair per parameter. Choices are written as option indices.
    #[must_use]
    pub fn to_query(&self, settings: &Settings) -> String {
        let mut pairs = vec![
            format!("seed={}", settings.seed),
            format!("w={}", settings.width),
            format!("h={}", settings.height),
        ];
        pairs.extend(
            self.params
                .iter()
                .zip(&settings.values)
                .map(|(param, value)| {
                    let value = match value {
                        Value::Int(v) => v.to_string(),
                        Value::Float(v) => v.to_string(),
                        Value::Bool(v) => u8::from(*v).to_string(),
                        Value::Choice(v) => v.to_string(),
                    };
                    format!("{}={value}", param.id)
                }),
        );

        pairs.join("&")
    }

    /// Reads settings from a query string written by [`Generator::to_query`]. Missing keys
    /// keep their defaults, so an empty query gives [`Generator::default_settings`]. A
    /// leading `?` or `#` is ignored. Values are not clamped here; [`Generator::generate`]
    /// does that.
    ///
    /// # Errors
    ///
    /// [`QueryError::UnknownKey`] for a key the generator does not have, and
    /// [`QueryError::BadValue`] for a value that does not parse as its key's type.
    pub fn parse_query(&self, query: &str) -> Result<Settings, QueryError> {
        let mut settings = self.default_settings();
        let query = query.trim_start_matches(['?', '#']);
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let bad = || QueryError::BadValue(key.to_owned());
            match key {
                "seed" => settings.seed = value.parse().map_err(|_| bad())?,
                "w" => settings.width = value.parse().map_err(|_| bad())?,
                "h" => settings.height = value.parse().map_err(|_| bad())?,
                _ => {
                    let index = self
                        .params
                        .iter()
                        .position(|p| p.id == key)
                        .ok_or_else(|| QueryError::UnknownKey(key.to_owned()))?;
                    settings.values[index] =
                        parse_value(self.params[index].kind, value).ok_or_else(bad)?;
                }
            }
        }

        Ok(settings)
    }
}

/// Parses `text` as a value of `kind`, or returns `None`.
fn parse_value(kind: ParamKind, text: &str) -> Option<Value> {
    match kind {
        ParamKind::Int { .. } => text.parse().ok().map(Value::Int),
        ParamKind::Float { .. } => text.parse().ok().map(Value::Float),
        ParamKind::Bool => match text {
            "1" | "true" => Some(Value::Bool(true)),
            "0" | "false" => Some(Value::Bool(false)),
            _ => None,
        },
        ParamKind::Choice(_) => text.parse().ok().map(Value::Choice),
    }
}
