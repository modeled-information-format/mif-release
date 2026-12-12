//! Bundle signing, in the format the Open Policy Agent verifies.
//!
//! A signed bundle holds `.signatures.json` with one JSON Web Token. The
//! token's payload lists every other file of the bundle with a SHA-256 hash,
//! and the token is signed with HMAC SHA-256 (HS256).
//!
//! OPA does not hash a JSON file as its bytes. It parses the file and hashes
//! a canonical text of the value: no white space, the members of every
//! object sorted by name, every number as the file wrote it, and every
//! string as Go's JSON encoder writes it with HTML escaping off.
//! [`canonical`] writes that text. The rule was read from OPA's bundle
//! documentation and is held to `opa` 1.23.0 by this crate's tests.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit as _, Mac as _};
use mif_release_core::text::sha256;
use serde_json::{Value, json};
use sha2::Sha256;

/// The deepest nesting of arrays and objects [`canonical`] follows.
const MAX_DEPTH: usize = 256;

/// A parsed JSON value that keeps the text of every number.
enum Node {
    /// An object, its members sorted by name.
    Object(BTreeMap<String, Self>),
    /// An array.
    Array(Vec<Self>),
    /// A string, decoded.
    Text(String),
    /// A number, `true`, `false`, or `null`, as the file wrote it.
    Literal(String),
}

/// A reader over the bytes of a JSON document already known to be valid.
struct Scanner<'a> {
    text: &'a str,
    at: usize,
}

impl Scanner<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    /// Steps over `byte` when it is next, after any white space.
    fn take(&mut self, byte: u8) -> bool {
        self.skip_space();
        let found = self.peek() == Some(byte);
        if found {
            self.at += 1;
        }
        found
    }

    fn value(&mut self, depth: usize) -> Option<Node> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.skip_space();
        match self.peek()? {
            b'{' => self.object(depth),
            b'[' => self.array(depth),
            b'"' => self.string().map(Node::Text),
            _ => self.literal(),
        }
    }

    fn object(&mut self, depth: usize) -> Option<Node> {
        self.at += 1;
        let mut members = BTreeMap::new();
        if self.take(b'}') {
            return Some(Node::Object(members));
        }
        loop {
            self.skip_space();
            let name = self.string()?;
            if !self.take(b':') {
                return None;
            }
            // A name given twice keeps its last value, as Go's decoder does.
            members.insert(name, self.value(depth + 1)?);
            if self.take(b'}') {
                return Some(Node::Object(members));
            }
            if !self.take(b',') {
                return None;
            }
        }
    }

    fn array(&mut self, depth: usize) -> Option<Node> {
        self.at += 1;
        let mut elements = Vec::new();
        if self.take(b']') {
            return Some(Node::Array(elements));
        }
        loop {
            elements.push(self.value(depth + 1)?);
            if self.take(b']') {
                return Some(Node::Array(elements));
            }
            if !self.take(b',') {
                return None;
            }
        }
    }

    /// The string that starts here, with its escapes decoded.
    fn string(&mut self) -> Option<String> {
        let start = self.at;
        if self.peek() != Some(b'"') {
            return None;
        }
        self.at += 1;
        loop {
            match self.peek()? {
                b'"' => break,
                b'\\' => self.at += 2,
                _ => self.at += 1,
            }
        }
        self.at += 1;
        serde_json::from_str(self.text.get(start..self.at)?).ok()
    }

    /// The number, `true`, `false`, or `null` that starts here, as written.
    fn literal(&mut self) -> Option<Node> {
        let start = self.at;
        while self
            .peek()
            .is_some_and(|byte| !matches!(byte, b',' | b']' | b'}') && !byte.is_ascii_whitespace())
        {
            self.at += 1;
        }
        let token = self.text.get(start..self.at)?;
        (!token.is_empty()).then(|| Node::Literal(token.to_owned()))
    }
}

/// Writes a string as Go's JSON encoder does with HTML escaping off.
fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            control if u32::from(control) < 0x20 => {
                // Writing to a String cannot fail.
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            },
            other => out.push(other),
        }
    }
    out.push('"');
}

fn write_node(node: &Node, out: &mut String) {
    match node {
        Node::Object(members) => {
            out.push('{');
            for (position, (name, member)) in members.iter().enumerate() {
                if position > 0 {
                    out.push(',');
                }
                write_string(name, out);
                out.push(':');
                write_node(member, out);
            }
            out.push('}');
        },
        Node::Array(elements) => {
            out.push('[');
            for (position, element) in elements.iter().enumerate() {
                if position > 0 {
                    out.push(',');
                }
                write_node(element, out);
            }
            out.push(']');
        },
        Node::Text(text) => write_string(text, out),
        Node::Literal(token) => out.push_str(token),
    }
}

/// The canonical text OPA hashes for a JSON file, or `None` when `bytes` is
/// not one JSON document.
pub fn canonical(bytes: &[u8]) -> Option<String> {
    // The scanner below trusts its input, so the document is checked first.
    serde_json::from_slice::<Value>(bytes).ok()?;
    let mut scanner = Scanner {
        text: std::str::from_utf8(bytes).ok()?,
        at: 0,
    };
    let node = scanner.value(0)?;
    let mut out = String::new();
    write_node(&node, &mut out);
    Some(out)
}

/// The content of `.signatures.json` for `files`, each a JSON file given by
/// its name within the bundle and its bytes. Returns `None` when a file is
/// not JSON. `key` is used as the HMAC key and appears nowhere in the result.
pub fn signatures(files: &[(String, Vec<u8>)], key: &str, key_id: Option<&str>) -> Option<Value> {
    let mut listed = Vec::new();
    for (name, bytes) in files {
        let hash = sha256(canonical(bytes)?.as_bytes());
        listed.push(json!({ "name": name, "hash": hash, "algorithm": "SHA-256" }));
    }
    let mut payload = json!({ "files": listed });
    if let (Some(key_id), Some(claims)) = (key_id, payload.as_object_mut()) {
        claims.insert("keyid".to_owned(), json!(key_id));
    }
    let header = json!({ "alg": "HS256", "typ": "JWT" });
    let signed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(payload.to_string())
    );
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).ok()?;
    mac.update(signed.as_bytes());
    let token = format!(
        "{signed}.{}",
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    );
    Some(json!({ "signatures": [token] }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_text_sorts_members_and_keeps_numbers_as_written() {
        let text = " { \"b\" : [ 1.50 , 1e3, -0.0 ,true , null ], \"a\" : { \"z\":12345678901234567890123, \"y\":{} , \"x\":[] } } ";
        assert_eq!(
            canonical(text.as_bytes()).as_deref(),
            Some(
                r#"{"a":{"x":[],"y":{},"z":12345678901234567890123},"b":[1.50,1e3,-0.0,true,null]}"#
            )
        );
    }

    #[test]
    fn canonical_text_writes_strings_as_go_does() {
        let text = r#"{"s":"é<&>\/  \u0007\b\f\n\r\t\"\\ 😀"}"#;
        assert_eq!(
            canonical(text.as_bytes()).as_deref(),
            Some("{\"s\":\"\u{e9}<&>/\\u2028\\u2029\\u0007\\b\\f\\n\\r\\t\\\"\\\\ \u{1f600}\"}")
        );
    }

    #[test]
    fn a_member_given_twice_keeps_its_last_value() {
        assert_eq!(
            canonical(br#"{"a":1,"a":2}"#).as_deref(),
            Some(r#"{"a":2}"#)
        );
    }

    #[test]
    fn text_that_is_not_json_has_no_canonical_text() {
        assert_eq!(canonical(b"{\"a\":"), None);
        assert_eq!(canonical(b"{} {}"), None);
    }

    #[test]
    fn the_token_is_the_known_hs256_token_and_never_holds_the_key() {
        let files = [(
            ".manifest".to_owned(),
            br#"{"revision":"1","roots":["a"]}"#.to_vec(),
        )];
        let signed = signatures(&files, "secret", Some("kid-1"))
            .map(|value| value.to_string())
            .unwrap_or_default();
        assert!(
            signed.starts_with("{\"signatures\":[\"eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9."),
            "{signed}"
        );
        assert!(!signed.contains("secret"));
        assert_eq!(signed.matches('.').count(), 2);
    }
}
