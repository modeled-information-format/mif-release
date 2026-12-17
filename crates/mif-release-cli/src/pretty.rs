//! The `pretty` form of each command's document: the same content as the
//! JSON, as text for a person.

use std::fmt::Write as _;

use serde_json::Value;

fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "none".to_owned(),
        other => other.to_string(),
    }
}

fn findings(into: &mut String, findings: &Value) {
    for finding in findings.as_array().into_iter().flatten() {
        let place: Vec<String> = ["path", "key", "attribute"]
            .iter()
            .filter_map(|field| finding.get(*field).map(text))
            .collect();
        let _ = writeln!(
            into,
            "  - {}: {}{}",
            text(&finding["title"]),
            text(&finding["detail"]),
            if place.is_empty() {
                String::new()
            } else {
                format!(" [{}]", place.join(", "))
            }
        );
    }
}

fn verdict(ok: &Value) -> &'static str {
    if ok == true { "ok" } else { "FAILED" }
}

fn changes(into: &mut String, list: &Value) {
    let _ = writeln!(
        into,
        "compared with {}: level {}{}; lowest next version {}",
        text(&list["previousVersion"]),
        text(&list["level"]),
        if list["breaking"] == true {
            ", breaking"
        } else {
            ""
        },
        text(&list["minimumVersion"])
    );
    for change in list["changes"].as_array().into_iter().flatten() {
        let consumers: Vec<String> = change["consumers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect();
        let _ = writeln!(
            into,
            "  - {} ({}): {}{}",
            text(&change["kind"]),
            text(&change["level"]),
            text(&change["summary"]),
            if consumers.is_empty() {
                String::new()
            } else {
                format!(" Affects: {}.", consumers.join(", "))
            }
        );
    }
    for refusal in list["refusals"].as_array().into_iter().flatten() {
        let _ = writeln!(
            into,
            "  - REFUSED {}: {}",
            text(&refusal["kind"]),
            text(&refusal["summary"])
        );
    }
}

/// Renders a command's document as text.
pub fn render(document: &Value) -> String {
    let mut out = String::new();
    for (option, value) in document["userDefaults"].as_object().into_iter().flatten() {
        let _ = writeln!(out, "--{option} {} (user default)", text(value));
    }
    match document["command"].as_str().unwrap_or_default() {
        "check" => {
            let _ = writeln!(
                out,
                "check {}: profile {}",
                verdict(&document["ok"]),
                text(&document["profile"])
            );
            for (entity_type, count) in document["records"].as_object().into_iter().flatten() {
                let _ = writeln!(out, "  {count} {entity_type}");
            }
            findings(&mut out, &document["findings"]);
        },
        "diff" => changes(&mut out, &document["changes"]),
        "build" => {
            let _ = writeln!(
                out,
                "built {} in {}: {} files, manifest sha256 {}",
                text(&document["version"]),
                text(&document["directory"]),
                text(&document["files"]),
                text(&document["manifestSha256"])
            );
        },
        "verify" => {
            let _ = writeln!(
                out,
                "verify {}: release {}, manifest sha256 {}",
                verdict(&document["ok"]),
                text(&document["version"]),
                text(&document["manifestSha256"])
            );
            for check in document["checks"].as_array().into_iter().flatten() {
                let _ = writeln!(out, "  {}: {}", text(&check["name"]), verdict(&check["ok"]));
                findings(&mut out, &check["findings"]);
            }
        },
        "describe" => {
            let _ = writeln!(
                out,
                "mif-release {}\ninterfaces:",
                text(&document["tool"]["version"])
            );
            for interface in document["interfaces"].as_array().into_iter().flatten() {
                let _ = writeln!(
                    out,
                    "  {} {}",
                    text(&interface["name"]),
                    text(&interface["version"])
                );
            }
            out.push_str("outputs:\n");
            for output in document["outputs"].as_array().into_iter().flatten() {
                let _ = writeln!(
                    out,
                    "  {} {}: {}",
                    text(&output["name"]),
                    text(&output["version"]),
                    text(&output["summary"])
                );
            }
            out.push_str("loaders:\n");
            for loader in document["loaders"].as_array().into_iter().flatten() {
                let _ = writeln!(out, "  {}", text(&loader["loader"]["name"]));
            }
        },
        "load" => load(&mut out, &document["verb"], &document["document"]),
        _ => out.push_str(&serde_json::to_string_pretty(document).unwrap_or_default()),
    }
    out
}

fn counts(summary: &Value) -> String {
    format!(
        "{} to create, {} to update, {} to retire, {} unchanged",
        text(&summary["create"]),
        text(&summary["update"]),
        text(&summary["retire"]),
        text(&summary["unchanged"])
    )
}

/// One line for an item of a plan or a result, or a difference.
fn item(into: &mut String, lead: &Value, entry: &Value) {
    let label: Vec<String> = ["notation", "attribute"]
        .iter()
        .filter_map(|field| entry.get(*field).map(text))
        .collect();
    let tail = entry
        .get("outcome")
        .or_else(|| entry.get("reason"))
        .or_else(|| entry.get("detail"));
    let _ = writeln!(
        into,
        "  {} {}{}{}",
        text(lead),
        text(&entry["id"]),
        if label.is_empty() {
            String::new()
        } else {
            format!(" ({})", label.join(", "))
        },
        tail.map_or_else(String::new, |tail| format!(": {}", text(tail)))
    );
}

fn load(into: &mut String, verb: &Value, document: &Value) {
    let release = text(&document["release"]["version"]);
    let target = text(&document["target"]);
    match verb.as_str().unwrap_or_default() {
        "describe" => {
            let _ = writeln!(
                into,
                "loader {} {}: {}\nreads: {}\nrecords the release version in: {}",
                text(&document["loader"]["name"]),
                text(&document["loader"]["version"]),
                text(&document["summary"]),
                document["reads"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(text)
                    .collect::<Vec<_>>()
                    .join(", "),
                text(&document["recordsVersionIn"])
            );
            for variable in document["environment"].as_array().into_iter().flatten() {
                let _ = writeln!(
                    into,
                    "  environment {}{}{}: {}",
                    text(&variable["name"]),
                    if variable["required"] == true {
                        ", required"
                    } else {
                        ""
                    },
                    if variable["secret"] == true {
                        ", secret"
                    } else {
                        ""
                    },
                    text(&variable["purpose"])
                );
            }
        },
        "plan" => {
            let _ = writeln!(
                into,
                "plan for release {release} to {target} (holds {}): {}",
                text(&document["targetRelease"]),
                counts(&document["summary"])
            );
            for entry in document["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|entry| entry["action"] != "unchanged")
            {
                item(into, &entry["action"], entry);
            }
        },
        "apply" => {
            let _ = writeln!(
                into,
                "apply {} for release {release} to {target}: {}",
                verdict(&document["ok"]),
                counts(&document["summary"])
                    .replace(" to ", " ")
                    .replace("create", "created")
                    .replace("update", "updated")
                    .replace("retire", "retired")
            );
            for entry in document["items"].as_array().into_iter().flatten() {
                item(into, &entry["action"], entry);
            }
            findings(into, &document["problems"]);
        },
        _ => {
            let _ = writeln!(
                into,
                "drift for release {release} against {target} (holds {}): {}",
                text(&document["targetRelease"]),
                if document["inSync"] == true {
                    "in sync".to_owned()
                } else {
                    format!(
                        "{} difference(s)",
                        document["differences"].as_array().map_or(0, Vec::len)
                    )
                }
            );
            for entry in document["differences"].as_array().into_iter().flatten() {
                item(into, &entry["kind"], entry);
            }
        },
    }
}
