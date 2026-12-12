use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Date;

/// One end of a validity interval `[start, end)`. `Open` is a known open end; `Unknown` is its own state (C04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Bound {
    Date(Date),
    Open,
    Unknown,
}

impl TryFrom<String> for Bound {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        match text.as_str() {
            "open" => Ok(Self::Open),
            "unknown" => Ok(Self::Unknown),
            date => Date::parse(date).map(Self::Date),
        }
    }
}

impl From<Bound> for String {
    fn from(bound: Bound) -> Self {
        match bound {
            Bound::Date(date) => date.to_string(),
            Bound::Open => "open".to_owned(),
            Bound::Unknown => "unknown".to_owned(),
        }
    }
}

/// Validity (eficácia) interval of a rule or provision version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validity {
    pub start: Bound,
    pub end: Bound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InForce {
    Yes,
    No,
    Unknown,
}

impl Validity {
    pub const UNKNOWN: Self = Self {
        start: Bound::Unknown,
        end: Bound::Unknown,
    };

    pub fn check(&self) -> Result<(), String> {
        if self.start == Bound::Open {
            return Err("validity start cannot be `open`".to_owned());
        }

        if let (Bound::Date(start), Bound::Date(end)) = (self.start, self.end)
            && end <= start
        {
            return Err(format!("validity end {end} is not after start {start}"));
        }

        Ok(())
    }

    pub fn in_force_on(&self, date: Date) -> InForce {
        let started = match self.start {
            Bound::Date(start) => date >= start,
            Bound::Open | Bound::Unknown => return InForce::Unknown,
        };
        let not_ended = match self.end {
            Bound::Date(end) => Some(date < end),
            Bound::Open => Some(true),
            Bound::Unknown => None,
        };

        match (started, not_ended) {
            (false, _) | (_, Some(false)) => InForce::No,
            (true, Some(true)) => InForce::Yes,
            (true, None) => InForce::Unknown,
        }
    }
}

impl Default for Validity {
    fn default() -> Self {
        Self::UNKNOWN
    }
}

/// Hierarchical provision address such as `art:5/inc:IV/ali:a` (docs/specs/01-corpus.md).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProvisionPath(String);

const PATH_KINDS: [&str; 7] = ["art", "cpt", "par", "inc", "ali", "item", "ementa"];

impl ProvisionPath {
    pub fn parse(text: &str) -> Result<Self, String> {
        let valid_segment = |segment: &str| {
            segment.split_once(':').is_some_and(|(kind, label)| {
                PATH_KINDS.contains(&kind)
                    && (1..=16).contains(&label.len())
                    && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })
        };

        if text.is_empty() || !text.split('/').all(valid_segment) {
            return Err(format!("invalid provision path `{text}`"));
        }

        Ok(Self(text.to_owned()))
    }

    pub fn child(&self, kind: &str, label: &str) -> Result<Self, String> {
        Self::parse(&format!("{}/{kind}:{label}", self.0))
    }

    pub fn parent(&self) -> Option<Self> {
        self.0.rsplit_once('/').map(|(parent, _)| Self(parent.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProvisionPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ProvisionPath {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::parse(&text)
    }
}

impl From<ProvisionPath> for String {
    fn from(path: ProvisionPath) -> Self {
        path.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(text: &str) -> Date {
        Date::parse(text).unwrap()
    }

    #[test]
    fn half_open_intervals() {
        let validity = Validity {
            start: Bound::Date(date("2020-01-01")),
            end: Bound::Date(date("2021-01-01")),
        };

        assert_eq!(validity.in_force_on(date("2019-12-31")), InForce::No);
        assert_eq!(validity.in_force_on(date("2020-01-01")), InForce::Yes);
        assert_eq!(validity.in_force_on(date("2021-01-01")), InForce::No);
    }

    #[test]
    fn unknown_bounds_are_never_treated_as_in_force() {
        assert_eq!(Validity::UNKNOWN.in_force_on(date("2020-01-01")), InForce::Unknown);

        let unknown_end = Validity {
            start: Bound::Date(date("2020-01-01")),
            end: Bound::Unknown,
        };
        assert_eq!(unknown_end.in_force_on(date("2025-01-01")), InForce::Unknown);
        assert_eq!(unknown_end.in_force_on(date("2019-01-01")), InForce::No);
    }

    #[test]
    fn rejects_inverted_or_open_start_intervals() {
        let inverted = Validity {
            start: Bound::Date(date("2021-01-01")),
            end: Bound::Date(date("2020-01-01")),
        };

        assert!(inverted.check().is_err());
        assert!(
            Validity {
                start: Bound::Open,
                end: Bound::Open
            }
            .check()
            .is_err()
        );
        assert!(
            serde_json::from_str::<Validity>(r#"{"start":"2020-01-01","end":"open"}"#)
                .unwrap()
                .check()
                .is_ok()
        );
    }

    #[test]
    fn provision_paths() {
        let path = ProvisionPath::parse("art:5/inc:IV").unwrap();

        assert_eq!(path.parent().unwrap().as_str(), "art:5");
        assert_eq!(path.child("ali", "a").unwrap().as_str(), "art:5/inc:IV/ali:a");
        assert!(ProvisionPath::parse("art:5/../x").is_err());
        assert!(ProvisionPath::parse("artigo:5").is_err());
        assert!(ProvisionPath::parse("").is_err());
    }
}
