use serde::de::Error as _;
use std::borrow::Borrow;

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RuleIdError {
    Empty,
    InvalidShape,
    EmptyComponent,
    InvalidComponentCharacters,
    InvalidComponentStart,
    InvalidSnakeCase,
}

impl fmt::Display for RuleIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Empty => "rule id must not be empty",
            Self::InvalidShape => "rule id must use `ru.<namespace>.<snake_case_slug>`",
            Self::EmptyComponent => "rule id must not contain empty dot-separated components",
            Self::InvalidComponentCharacters => {
                "rule id components must contain only ASCII lowercase letters, digits, and `_`"
            }
            Self::InvalidComponentStart => {
                "rule id components must start with an ASCII lowercase letter"
            }
            Self::InvalidSnakeCase => {
                "rule id components must use compact snake_case without empty parts"
            }
        };
        f.write_str(message)
    }
}

impl std::error::Error for RuleIdError {}

/// Syntactically valid Orthos rule identifier.
///
/// Construction is fallible by design; there is no `From<&str>` escape hatch.
/// YAML deserialization validates the identifier before this type exists.
///
/// ```compile_fail
/// use orthos::RuleId;
///
/// let _id: RuleId = "ru.grammar.some_rule".into();
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(transparent)]
pub struct RuleId(String);

impl RuleId {
    pub fn new(value: impl Into<String>) -> std::result::Result<Self, RuleIdError> {
        let value = value.into();
        validate_rule_id_value(&value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for RuleId {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(D::Error::custom)
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for RuleId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for RuleId {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl std::str::FromStr for RuleId {
    type Err = RuleIdError;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl TryFrom<String> for RuleId {
    type Error = RuleIdError;

    fn try_from(value: String) -> std::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for RuleId {
    type Error = RuleIdError;

    fn try_from(value: &str) -> std::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl PartialEq<str> for RuleId {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for RuleId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

fn validate_rule_id_value(value: &str) -> std::result::Result<(), RuleIdError> {
    if value.trim().is_empty() {
        return Err(RuleIdError::Empty);
    }
    let mut components = value.split('.');
    if components.next() != Some("ru") {
        return Err(RuleIdError::InvalidShape);
    }
    let rest = components.collect::<Vec<_>>();
    if rest.len() < 2 {
        return Err(RuleIdError::InvalidShape);
    }
    for component in rest {
        if component.is_empty() {
            return Err(RuleIdError::EmptyComponent);
        }
        let first = component.chars().next().ok_or(RuleIdError::EmptyComponent)?;
        if !component
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
        {
            return Err(RuleIdError::InvalidComponentCharacters);
        }
        if !first.is_ascii_lowercase() {
            return Err(RuleIdError::InvalidComponentStart);
        }
        if component.ends_with('_') || component.contains("__") {
            return Err(RuleIdError::InvalidSnakeCase);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SourceRefIdError;

impl fmt::Display for SourceRefIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("source id must not be empty")
    }
}

impl std::error::Error for SourceRefIdError {}

/// Non-empty source registry identifier, distinct from a [`RuleId`].
///
/// The semantic distinction is compiler-enforced even though both IDs serialize
/// as strings:
///
/// ```compile_fail
/// use orthos::{RuleId, SourceRefId};
///
/// fn select_rule(_: RuleId) {}
/// let source = SourceRefId::new("project_internal").unwrap();
/// select_rule(source);
/// ```
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(transparent)]
pub struct SourceRefId(String);

impl SourceRefId {
    pub fn new(value: impl Into<String>) -> std::result::Result<Self, SourceRefIdError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(SourceRefIdError);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for SourceRefId {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(D::Error::custom)
    }
}

impl fmt::Display for SourceRefId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for SourceRefId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for SourceRefId {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl std::str::FromStr for SourceRefId {
    type Err = SourceRefIdError;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl TryFrom<&str> for SourceRefId {
    type Error = SourceRefIdError;

    fn try_from(value: &str) -> std::result::Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl PartialEq<str> for SourceRefId {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for SourceRefId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}
