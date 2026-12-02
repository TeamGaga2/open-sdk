//! Distinct types for each kind of ID.
//!
//! One type per ID, so mistakes like passing a channel ID where a message ID is required
//! are caught at compile time.
//! The inner value is a `u64`. It is serialized as a string when talking to the server
//! (snowflake IDs exceed JavaScript's safe integer range), and deserialization accepts
//! both strings and numbers.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

macro_rules! define_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(u64);

        impl $name {
            /// Build from the raw numeric value.
            pub const fn new(value: u64) -> Self {
                Self(value)
            }

            /// The raw numeric value.
            pub const fn get(self) -> u64 {
                self.0
            }
        }

        impl From<u64> for $name {
            fn from(value: u64) -> Self {
                Self(value)
            }
        }

        impl From<$name> for u64 {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl FromStr for $name {
            type Err = std::num::ParseIntError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                s.parse().map(Self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                deserializer.deserialize_any(U64Visitor).map(Self)
            }
        }
    };
}

define_id!(
    /// Bot ID. Same as the application ID.
    BotId
);
define_id!(
    /// Community ID.
    CommunityId
);
define_id!(
    /// Channel ID. A category is also a channel, so a category ID uses this type too.
    ChannelId
);
define_id!(
    /// Message ID.
    MessageId
);
define_id!(
    /// User ID.
    UserId
);
define_id!(
    /// Role ID.
    RoleId
);
define_id!(
    /// Slash command ID.
    CommandId
);
define_id!(
    /// Post ID.
    PostId
);
define_id!(
    /// Topic ID.
    TopicId
);

struct U64Visitor;

impl Visitor<'_> for U64Visitor {
    type Value = u64;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an unsigned integer or a string containing one")
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<u64, E> {
        Ok(v)
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<u64, E> {
        u64::try_from(v).map_err(|_| E::invalid_value(de::Unexpected::Signed(v), &self))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<u64, E> {
        v.parse()
            .map_err(|_| E::invalid_value(de::Unexpected::Str(v), &self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_string_and_accepts_both_forms() {
        let id = ChannelId::new(94821959711330304);
        assert_eq!(
            serde_json::to_string(&id).unwrap(),
            r#""94821959711330304""#
        );
        let from_str: ChannelId = serde_json::from_str(r#""94821959711330304""#).unwrap();
        let from_num: ChannelId = serde_json::from_str("94821959711330304").unwrap();
        assert_eq!(from_str, id);
        assert_eq!(from_num, id);
        assert!(serde_json::from_str::<ChannelId>(r#""abc""#).is_err());
        assert!(serde_json::from_str::<ChannelId>("-1").is_err());
    }
}
