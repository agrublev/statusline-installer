//! Reads only `oauthAccount` from each JSON value in `.claude.json`, skipping the rest
//! of the (often large) file without building it, with jq's view of each value.

use std::fmt;

use serde::de::{self, IgnoredAny, MapAccess, Visitor};
use serde_json::{Deserializer, Value};

const KEY: &str = "oauthAccount";
/// With `arbitrary_precision`, serde_json hands a number over as a one-key map.
const NUMBER_TOKEN: &str = "$serde_json::private::Number";

/// One top-level value as `.oauthAccount` sees it: `Ok(member or null)`, or `Err`
/// when indexing it fails (it is not an object or null).
struct Top(Result<Value, ()>);

impl<'de> de::Deserialize<'de> for Top {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(TopVisitor)
    }
}

struct TopVisitor;

impl<'de> Visitor<'de> for TopVisitor {
    type Value = Top;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Top, A::Error> {
        let mut found = Value::Null;
        while let Some(key) = map.next_key::<std::borrow::Cow<'de, str>>()? {
            if key == NUMBER_TOKEN {
                map.next_value::<IgnoredAny>()?;
                return Ok(Top(Err(())));
            }
            if key == KEY {
                found = map.next_value()?; // Last duplicate wins, as in jq.
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(Top(Ok(found)))
    }

    fn visit_unit<E>(self) -> Result<Top, E> {
        Ok(Top(Ok(Value::Null)))
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Top, A::Error> {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Top(Err(())))
    }

    fn visit_bool<E>(self, _: bool) -> Result<Top, E> {
        Ok(Top(Err(())))
    }

    fn visit_str<E>(self, _: &str) -> Result<Top, E> {
        Ok(Top(Err(())))
    }

    fn visit_u64<E>(self, _: u64) -> Result<Top, E> {
        Ok(Top(Err(())))
    }

    fn visit_i64<E>(self, _: i64) -> Result<Top, E> {
        Ok(Top(Err(())))
    }

    fn visit_f64<E>(self, _: f64) -> Result<Top, E> {
        Ok(Top(Err(())))
    }
}

/// `.oauthAccount` of every value in `text` up to the first parse error; `Err` where
/// jq's index fails.
pub fn accounts(text: &str) -> Vec<Result<Value, ()>> {
    let mut stream = Deserializer::from_str(text).into_iter::<Top>();
    std::iter::from_fn(|| stream.next()?.ok().map(|top| top.0)).collect()
}
