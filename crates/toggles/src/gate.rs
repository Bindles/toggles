use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The gates of one flag.
///
/// An empty `Gates` means the flag does not exist, so every check is off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gates {
    /// On for everyone when `Some(true)`. `Some(false)` is the same as `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boolean: Option<bool>,

    /// Actor ids that always see the flag.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub actors: BTreeSet<String>,

    /// The percentage of actors that see the flag, from 0 to 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percentage: Option<u8>,
}

impl Gates {
    /// No gate is set, so the flag is off for everyone.
    pub fn is_empty(&self) -> bool {
        self.boolean != Some(true) && self.actors.is_empty() && self.percentage.is_none()
    }

    /// Is this flag on for `actor`? `None` asks for an anonymous visitor.
    pub fn enabled(&self, flag: &str, actor: Option<&str>) -> bool {
        if self.boolean == Some(true) {
            return true;
        }

        let Some(actor) = actor else {
            return false;
        };

        if self.actors.contains(actor) {
            return true;
        }

        self.percentage
            .is_some_and(|percentage| bucket(flag, actor) < percentage)
    }
}

/// The stable bucket of `actor` for `flag`, from 0 to 99.
///
/// FNV-1a keeps the result the same across processes, unlike `DefaultHasher`.
fn bucket(flag: &str, actor: &str) -> u8 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in flag
        .bytes()
        .chain(b":".iter().copied())
        .chain(actor.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }

    (hash % 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boolean_gate_wins() {
        let gates = Gates {
            boolean: Some(true),
            ..Gates::default()
        };

        assert!(gates.enabled("search", None));
        assert!(gates.enabled("search", Some("anyone")));
    }

    #[test]
    fn a_false_boolean_is_no_gate() {
        let gates = Gates {
            boolean: Some(false),
            ..Gates::default()
        };

        assert!(gates.is_empty());
        assert!(!gates.enabled("search", Some("anyone")));
    }

    #[test]
    fn the_actor_gate_matches_exactly() {
        let gates = Gates {
            actors: ["user-1".to_owned()].into(),
            ..Gates::default()
        };

        assert!(gates.enabled("search", Some("user-1")));
        assert!(!gates.enabled("search", Some("user-10")));
        assert!(!gates.enabled("search", None));
    }

    #[test]
    fn the_bucket_is_stable_and_in_range() {
        assert_eq!(bucket("search", "user-1"), bucket("search", "user-1"));
        for n in 0..1_000 {
            assert!(bucket("search", &format!("user-{n}")) < 100);
        }
    }

    #[test]
    fn a_different_flag_picks_a_different_bucket() {
        let actor = "user-1";
        assert_ne!(bucket("search", actor), bucket("checkout", actor));
    }

    #[test]
    fn the_percentage_is_roughly_the_share_of_actors() {
        let gates = Gates {
            percentage: Some(50),
            ..Gates::default()
        };

        let on = (0..1_000)
            .filter(|n| {
                let actor = format!("user-{n}");
                gates.enabled("search", Some(actor.as_str()))
            })
            .count();

        assert!((400..=600).contains(&on), "{on} of 1000 actors were on");
    }
}
