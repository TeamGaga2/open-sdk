//! 各类 ID 的独立类型。
//!
//! 每种 ID 一个类型，编译期就能拦住「把频道 ID 传成消息 ID」这类错误。
//! 内部是 `u64`，与服务端交互时序列化为字符串（雪花 ID 超出 JavaScript 安全整数范围），
//! 反序列化时同时接受字符串和数字。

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
            /// 由原始数值构造。
            pub const fn new(value: u64) -> Self {
                Self(value)
            }

            /// 原始数值。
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
    /// Bot ID，与应用 ID 相同。
    BotId
);
define_id!(
    /// 社区 ID。
    CommunityId
);
define_id!(
    /// 频道 ID。分类也是一种频道，分类 ID 同样用这个类型。
    ChannelId
);
define_id!(
    /// 消息 ID。
    MessageId
);
define_id!(
    /// 用户 ID。
    UserId
);
define_id!(
    /// 身份组 ID。
    RoleId
);
define_id!(
    /// 斜杠命令 ID。
    CommandId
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
