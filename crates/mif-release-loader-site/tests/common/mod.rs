//! What the tests of the site loader share: targets, runs, and a strict
//! check that text is well-formed XML.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mif_release_core::release::Release;
use mif_release_loader::kit::{self, Target};
use mif_release_loader::{Drift, Env, Loader, Outcome, Plan, Run};
use mif_release_loader_site::Site;
use serde_json::json;

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

pub fn releases() -> (Release, Release) {
    kit::fixture_releases(&repo()).unwrap()
}

pub fn both() -> [Release; 2] {
    releases().into()
}

/// Whether a path within the target is a page of the static site.
pub fn is_html(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "html")
}

/// Whether a path within the target is a Confluence page body.
pub fn is_xml(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "xml")
}

pub fn fresh() -> Target {
    let dir = kit::scratch("site").unwrap().join("target");
    Target {
        config: json!({ "directory": dir }),
        env: Env::new(),
    }
}

pub fn directory(target: &Target) -> PathBuf {
    PathBuf::from(target.config["directory"].as_str().unwrap())
}

pub fn files(target: &Target) -> BTreeMap<String, String> {
    let held = kit::files_under(&directory(target)).unwrap();
    held.into_iter()
        .map(|(path, bytes)| (path, String::from_utf8(bytes).unwrap()))
        .collect()
}

pub fn plan(release: &Release, target: &Target) -> Plan {
    Site.plan(&Run {
        release,
        config: &target.config,
        env: &target.env,
    })
    .unwrap()
}

pub fn apply(release: &Release, target: &Target) -> Outcome {
    Site.apply(&Run {
        release,
        config: &target.config,
        env: &target.env,
    })
    .unwrap()
}

pub fn drift(release: &Release, target: &Target) -> Drift {
    Site.drift(&Run {
        release,
        config: &target.config,
        env: &target.env,
    })
    .unwrap()
}

fn name_end(text: &str) -> usize {
    text.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_' | '.')))
        .unwrap_or(text.len())
}

/// Checks that every `&` in `text` starts one of the references XML knows
/// without a document type, and that it holds no `<`.
fn check_text(text: &str) -> Result<(), String> {
    if text.contains('<') {
        return Err(format!("a raw < in {text:?}"));
    }
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        let after = &rest[at + 1..];
        let end = after
            .find(';')
            .ok_or_else(|| format!("a raw & in {text:?}"))?;
        let name = &after[..end];
        let numeric = name.strip_prefix('#').is_some_and(|digits| {
            digits.strip_prefix('x').map_or_else(
                || !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()),
                |hex| !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()),
            )
        });
        if !numeric && !["amp", "lt", "gt", "quot", "apos"].contains(&name) {
            return Err(format!("the reference &{name}; is not one XML knows"));
        }
        rest = &after[end + 1..];
    }
    Ok(())
}

/// Reads the attributes of a start tag; returns whether the tag closes
/// itself.
fn check_attributes(mut rest: &str) -> Result<bool, String> {
    let mut seen = Vec::new();
    loop {
        let trimmed = rest.trim_start();
        if trimmed.is_empty() {
            return Ok(false);
        }
        if trimmed == "/" {
            return Ok(true);
        }
        if trimmed.len() == rest.len() {
            return Err(format!("no space before the attribute at {rest:?}"));
        }
        let end = name_end(trimmed);
        let (name, after) = trimmed.split_at(end);
        if name.is_empty() || seen.contains(&name) {
            return Err(format!(
                "a missing or repeated attribute name at {trimmed:?}"
            ));
        }
        seen.push(name);
        let value = after
            .strip_prefix("=\"")
            .ok_or_else(|| format!("the attribute {name} has no quoted value"))?;
        let close = value
            .find('"')
            .ok_or_else(|| format!("the attribute {name} is not closed"))?;
        check_text(&value[..close])?;
        rest = &value[close + 1..];
    }
}

/// A strict check that `document` is well-formed XML: one root element,
/// every tag closed in order, every attribute quoted, and no raw `<` or `&`.
/// It allows a leading `<!DOCTYPE html>` and CDATA sections, and nothing
/// else that starts with `<!` or `<?`.
pub fn well_formed(document: &str) -> Result<(), String> {
    let mut rest = document.strip_prefix("<!DOCTYPE html>").unwrap_or(document);
    let mut open: Vec<&str> = Vec::new();
    let mut roots = 0;
    while !rest.is_empty() {
        let Some(at) = rest.find('<') else {
            if !rest.trim().is_empty() {
                return Err(format!("text after the root element: {rest:?}"));
            }
            break;
        };
        let (text, tag) = rest.split_at(at);
        check_text(text)?;
        if open.is_empty() && !text.trim().is_empty() {
            return Err(format!("text outside the root element: {text:?}"));
        }
        if let Some(section) = tag.strip_prefix("<![CDATA[") {
            if open.is_empty() {
                return Err("a CDATA section outside the root element".to_owned());
            }
            let end = section.find("]]>").ok_or("a CDATA section is not closed")?;
            rest = &section[end + 3..];
            continue;
        }
        let end = tag.find('>').ok_or("a tag is not closed")?;
        let inside = &tag[1..end];
        rest = &tag[end + 1..];
        if let Some(name) = inside.strip_prefix('/') {
            if open.pop() != Some(name) {
                return Err(format!(
                    "</{name}> closes an element that is not the open one"
                ));
            }
            continue;
        }
        let name = &inside[..name_end(inside)];
        if name.is_empty() || !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return Err(format!("<{inside}> is not a tag"));
        }
        if open.is_empty() {
            roots += 1;
        }
        if !check_attributes(&inside[name.len()..])? {
            open.push(name);
        }
    }
    if let Some(name) = open.last() {
        return Err(format!("<{name}> is never closed"));
    }
    if roots != 1 {
        return Err(format!("{roots} root elements"));
    }
    Ok(())
}

/// A Confluence storage-format body as one XML document.
pub fn wrapped(body: &str) -> String {
    format!("<body xmlns:ac=\"urn:example:ac\" xmlns:ri=\"urn:example:ri\">{body}</body>")
}

/// `text` without its CDATA sections.
pub fn without_cdata(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, section)) = rest.split_once("<![CDATA[") {
        out.push_str(before);
        rest = section.split_once("]]>").map_or("", |(_, after)| after);
    }
    out + rest
}
