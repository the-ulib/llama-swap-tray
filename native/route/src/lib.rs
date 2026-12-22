//! Read an unambiguous top-level model from a UTF-8 JSON request.
//! No admission decisions are made here. None asks Python to parse normally.
#![forbid(unsafe_code)]

use pyo3::prelude::*;
use pyo3::types::PyBytes;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

struct Request;

impl<'de> Visitor<'de> for Request {
    type Value = &'de str;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a request with a single model name")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
        let mut model = None;
        // Borrowed keys force a fallback on escapes, including escaped duplicates.
        while let Some(key) = map.next_key::<&str>()? {
            if key == "model" {
                if model.is_some() {
                    return Err(de::Error::duplicate_field("model"));
                }
                model = Some(map.next_value::<&str>()?);
            } else {
                map.next_value::<Discard>()?;
            }
        }
        model.ok_or_else(|| de::Error::missing_field("model"))
    }
}

// Visit the complete document. IgnoredAny can skip invalid UTF-8 in unknown
// fields and bypass serde_json's normal recursion and numeric range checks.
// Borrow large strings (such as image URLs) whenever they contain no escapes.
struct Discard;

impl<'de> Deserialize<'de> for Discard {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Discard)
    }
}

impl<'de> Visitor<'de> for Discard {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self, M::Error> {
        while map.next_entry::<Discard, Discard>()?.is_some() {}
        Ok(self)
    }

    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Self, S::Error> {
        while seq.next_element::<Discard>()?.is_some() {}
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }
}

fn extract(raw: &[u8]) -> Option<&str> {
    let mut parser = serde_json::Deserializer::from_slice(raw);
    let model = parser.deserialize_map(Request).ok()?;
    parser.end().ok()?;
    Some(model)
}

#[pyfunction]
fn model_v1(py: Python<'_>, raw: &Bound<'_, PyBytes>) -> Option<String> {
    // A live PyBytes reference owns this immutable buffer for the whole call.
    let bytes = raw.as_bytes();
    py.detach(|| extract(bytes).map(str::to_owned))
}

#[pymodule]
fn modelvault_tray_route(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(model_v1, module)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_top_level_model() {
        let data = r#" {"details":[{"model":"other","k\n":"quote\""},true,false,null,1,-2,2.1e3],"model":"測試🦙","stream":false} "#;
        assert_eq!(extract(data.as_bytes()), Some("測試🦙"));
        assert_eq!(extract(br#"{"model":""}"#), Some(""));
    }

    #[test]
    fn ambiguous_or_unhandled_values_fall_back() {
        for data in [
            r#"["wrong"]"#,
            r#"{}"#,
            r#"{"model":null}"#,
            r#"{"model":0}"#,
            r#"{"model":{}}"#,
            r#"{"model":"a","model":"b"}"#,
            r#"{"model":"a","mode\u006c":"b"}"#,
            r#"{"mo\u0064el":"a"}"#,
            r#"{"model":"\u0061"}"#,
            r#"{"nested":{"model":"a"}}"#,
            r#"{"model":"a"} true"#,
            r#"{"model":"a","x":1e999}"#,
            r#"{"model":"a","x":NaN}"#,
            r#"{"model":"a","x":[1,]}"#,
            r#"{"model":"a","x":"\q"}"#,
            r#"{"model":"a","x":{"\ud800":true}}"#,
        ] {
            assert_eq!(extract(data.as_bytes()), None, "{data}");
        }
    }

    #[test]
    fn invalid_bytes_and_deep_documents_fall_back() {
        assert_eq!(extract(b"{\"model\":\"a\",\"x\":\"\xff\"}"), None);
        assert_eq!(extract(b"{\"model\":\"a\",\"x\":{\"k\xff\":0}}"), None);
        let deep = format!(
            r#"{{"model":"a","x":{}0{}}}"#,
            "[".repeat(200),
            "]".repeat(200)
        );
        assert_eq!(extract(deep.as_bytes()), None);
        let huge = format!(r#"{{"model":"a","x":{}}}"#, "9".repeat(5000));
        assert_eq!(extract(huge.as_bytes()), None);
    }

    #[test]
    fn detects_truncation_at_every_byte() {
        let data = r#"{"model":"llama","image":[{"tag":"嵌入","value":"abc"}]}"#.as_bytes();
        for i in 0..data.len() {
            assert_eq!(extract(&data[..i]), None);
        }
        assert_eq!(extract(data), Some("llama"));
    }
}
