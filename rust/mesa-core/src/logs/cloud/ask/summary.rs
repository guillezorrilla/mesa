//! An Ask's range told in lines (range-summary.ts): its error groups, severity counts and deploys,
//! and a few samples of each group.

use serde_json::{Value, json};

use crate::logs::cloud::ask::focus::Focus;
use crate::logs::cloud::errors::groups::{folded_message, name_of};
use crate::logs::cloud::since::date_parse;
use crate::shared::formats::js_json::compact;
use crate::vault::map::clip;

/// range-summary.ts `LISTED`, `SAMPLES`, `TITLE_LIMIT`, `SAMPLE_HEAD`.
const LISTED: usize = 20;
const SAMPLES: usize = 3;
pub(super) const TITLE_LIMIT: usize = 300;
const SAMPLE_HEAD: usize = 1000;
/// The other groups listed beside those asked about.
const OTHERS: usize = 5;
/// So few groups are each told whole.
const FEW: usize = 3;

/// How the messages and values of `group` vary, and the groups its incident links it with.
fn group_detail(group: &Value, errors: &Value) -> Vec<String> {
    fn list(v: &Value) -> &[Value] {
        v.as_array().map(Vec::as_slice).unwrap_or_default()
    }
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut lines = Vec::new();
    if let variants @ [_, _, ..] = list(&group["variants"]) {
        lines.extend(variants.iter().map(|v| {
            let message = clip(&text(&v["message"]), TITLE_LIMIT);
            format!("  - message x{}: {message}", num(&v["count"]))
        }));
    }
    for facet in list(&group["facets"]) {
        let values: Vec<String> = list(&facet["values"])
            .iter()
            .map(|v| format!("{} x{}", text(&v["value"]), num(&v["count"])))
            .collect();
        lines.push(format!(
            "  - {}: {}",
            text(&facet["key"]),
            values.join(", ")
        ));
    }
    let own = json!(name_of(group));
    for link in list(&errors["incidents"])
        .iter()
        .flat_map(|i| list(&i["links"]))
    {
        let other = match (link["from"] == own, link["to"] == own) {
            (true, _) => &link["to"],
            (_, true) => &link["from"],
            _ => continue,
        };
        let named = list(&errors["groups"])
            .iter()
            .find(|g| *other == name_of(g));
        let other = named.map_or(other, |g| &g["message"]);
        lines.push(format!(
            "  - related by {} ({}), strength {}: {}",
            text(&link["reason"]),
            text(&link["detail"]),
            num(&link["strength"]),
            clip(&text(other), TITLE_LIMIT)
        ));
    }
    lines
}

fn num(v: &Value) -> String {
    cli_help::js::number_to_string(v.as_f64().unwrap_or(f64::NAN))
}

/// range-summary.ts `rangeSummary`, cut by lines to `max_bytes`.
pub(super) fn range_summary(facts: &Value, focus: &Focus, max_bytes: f64) -> String {
    let shown = |count: usize, total: usize| {
        if count < total {
            format!("{count} of {total}")
        } else {
            total.to_string()
        }
    };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut lines = vec![
        format!(
            "Over the whole range (since {}), not only the entries below:",
            text(&facts["since"])
        ),
        String::new(),
    ];
    let errors = &facts["errors"];
    if errors.get("failed").is_some() {
        lines.push(format!(
            "Error groups: not read ({}).",
            text(&errors["failed"])
        ));
    } else {
        let mut groups = errors["groups"].as_array().cloned().unwrap_or_default();
        // Biggest first still, after those the question is about.
        groups.sort_by_key(|g| !focus.has(g));
        let about = groups.iter().filter(|g| focus.has(g)).count();
        let most = match focus.none() {
            true => LISTED,
            false => about + OTHERS,
        };
        lines.push(format!(
            "Error groups ({}), {}biggest first:",
            shown(most.min(groups.len()), groups.len()),
            match about {
                0 => "",
                _ => "those asked about, then the ",
            }
        ));
        if about == 0 && focus.entries.is_empty() && !focus.none() {
            lines.push("The error group asked about is not among these in this range.".into());
        }
        for (project, time) in errors["readFrom"].as_object().into_iter().flatten() {
            lines.push(format!(
                "Those of {project} are of its newest errors only, back to {}: a group's count and first time start there, and older errors are in the severity counts alone.",
                text(time)
            ));
        }
        for (i, g) in groups.iter().take(most).enumerate() {
            let badge = match g["badge"].as_str() {
                Some("new") => " New,",
                Some("back") => " Back again,",
                _ => "",
            };
            let services: Vec<String> = g["services"]
                .as_array()
                .into_iter()
                .flatten()
                .map(text)
                .collect();
            let services = if services.is_empty() {
                "no service".to_owned()
            } else {
                services.join(", ")
            };
            lines.push(format!(
                "- x{} in {} ({services}),{badge} first {}, last {}: {} (group {})",
                num(&g["count"]),
                text(&g["project"]),
                text(&g["firstSeen"]),
                text(&g["lastSeen"]),
                clip(&text(&g["message"]), TITLE_LIMIT),
                clip(&text(&g["id"]), 80)
            ));
            if i < about || groups.len() <= FEW {
                lines.extend(group_detail(g, errors));
            }
        }
        if groups.is_empty() {
            lines.push("- none".into());
        }
    }
    lines.push(String::new());
    let volume = &facts["volume"];
    let severities = |pairs: Vec<(String, String)>| {
        pairs
            .into_iter()
            .map(|(s, c)| format!("{s} {c}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if volume.get("failed").is_some() {
        lines.push(format!(
            "Severity counts: not read ({}).",
            text(&volume["failed"])
        ));
    } else if volume["counted"] != true {
        lines.push(format!(
            "Severity counts: not counted ({}).",
            text(&volume["why"])
        ));
    } else {
        let mut totals: Vec<(String, String)> = Vec::new();
        for s in volume["severities"].as_array().into_iter().flatten() {
            let (name, count) = (text(&s["severity"]), num(&s["count"]));
            match totals.iter_mut().find(|(n, _)| *n == name) {
                Some(kept) => kept.1 = count,
                None => totals.push((name, count)),
            }
        }
        lines.push(format!(
            "Severity counts over the range, Cloud Monitoring: {}",
            severities(totals)
        ));
        let services = volume["services"].as_array().cloned().unwrap_or_default();
        if !services.is_empty() {
            lines.push(format!(
                "Per service ({}):",
                shown(LISTED.min(services.len()), services.len())
            ));
            for s in services.iter().take(LISTED) {
                let counts = s["severities"]
                    .as_object()
                    .cloned()
                    .map(crate::shared::formats::js_json::object_order)
                    .unwrap_or_default();
                let counts = counts.iter().map(|(k, v)| (k.clone(), num(v))).collect();
                lines.push(format!(
                    "- {}/{} ({}): {}",
                    text(&s["project"]),
                    text(&s["name"]),
                    text(&s["kind"]),
                    severities(counts)
                ));
            }
        }
    }
    lines.push(String::new());
    let deploys = &facts["deploys"];
    if deploys.get("failed").is_some() {
        lines.push(format!("Deploys: not read ({}).", text(&deploys["failed"])));
    } else {
        let mut list = deploys["deploys"].as_array().cloned().unwrap_or_default();
        // ISO times: localeCompare reads them in code unit order.
        list.sort_by(|a, b| text(&b["at"]).cmp(&text(&a["at"])));
        let when = match facts["deploysSince"].as_str() {
            Some(since) => format!("since {since}"),
            None => "in the range".into(),
        };
        let told = |d: &Value| {
            format!(
                "{} {}/{} revision {} ({})",
                text(&d["at"]),
                text(&d["project"]),
                text(&d["service"]),
                text(&d["revision"]),
                text(&d["source"])
            )
        };
        for entry in &focus.entries {
            let at = |v: &Value| date_parse(v.as_str().unwrap_or_default());
            let before = list.iter().find(|d| {
                d["project"] == entry["project"]
                    && d["service"] == entry["service"]
                    && at(&d["at"]) <= at(&entry["time"])
            });
            let line = before.map(|d| {
                format!(
                    "The last deploy before [{}]: {}",
                    text(&entry["id"]),
                    told(d)
                )
            });
            lines.extend(line);
        }
        if list.is_empty() {
            lines.push(format!(
                "Deploys {when}: none found. A GKE deploy shows only when the newest entries read reach it."
            ));
        } else {
            let most = if focus.entries.is_empty() {
                LISTED
            } else {
                OTHERS
            };
            lines.push(format!(
                "Deploys {when} ({}), newest first:",
                shown(most.min(list.len()), list.len())
            ));
            lines.extend(list.iter().take(most).map(|d| format!("- {}", told(d))));
        }
        for note in deploys["notes"].as_array().into_iter().flatten() {
            lines.push(format!(
                "Deploys not read from {}: {}",
                text(&note["project"]),
                text(&note["message"])
            ));
        }
    }
    let mut kept = Vec::new();
    let mut bytes = 0;
    for line in lines {
        bytes += line.len() + 1;
        if bytes as f64 > max_bytes {
            kept.push("... (the summary was cut here)".to_owned());
            break;
        }
        kept.push(line);
    }
    kept.join("\n")
}

/// range-summary.ts `groupSamples`: a few deduplicated samples of each group, as JSON lines.
pub(super) fn group_samples(groups: &[Value], focus: &Focus) -> Vec<String> {
    let mut out = Vec::new();
    let asked = |g: &&Value| focus.none() || focus.has(g);
    for g in groups.iter().filter(asked).take(LISTED) {
        let samples: Vec<Value> = match g["samples"].as_array().filter(|s| !s.is_empty()) {
            Some(samples) => samples
                .iter()
                .map(|e| json!({"time": e["time"], "service": e["service"], "message": e["message"]}))
                .collect(),
            None => {
                let sample = g["sample"].as_str().filter(|s| !s.is_empty()).or(g["message"].as_str());
                vec![json!({"time": g["lastSeen"], "service": g["services"].get(0).cloned().unwrap_or(Value::Null), "message": sample})]
            }
        };
        let mut seen: Vec<String> = Vec::new();
        let group = clip(g["id"].as_str().unwrap_or_default(), 80);
        for s in samples {
            let message = s["message"].as_str().unwrap_or_default();
            let key =
                crate::logs::normalize::strict(message.split('\n').next().unwrap_or_default());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            if seen.len() > SAMPLES {
                break;
            }
            let line = json!({"group": group, "time": s["time"], "service": s["service"], "message": folded_message(message, SAMPLE_HEAD)});
            out.push(compact(&line));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_has_the_last_deploy_before_it() {
        let deploy = |at: &str, service: &str| json!({"at": at, "project": "tide-1", "service": service, "revision": at, "source": "logs"});
        let facts = json!({"since": "1h", "errors": {"groups": []},
            "volume": {"counted": false, "why": ""}, "deploysSince": "2026-11-24T10:00:00.000Z",
            "deploys": {"deploys": [deploy("2026-11-30T10:00:00Z", "harbor"), deploy("2026-11-28T10:00:00Z", "harbor"),
                deploy("2026-12-01T09:00:00Z", "tide"), deploy("2026-12-01T11:00:00Z", "harbor")]}});
        let focus = Focus {
            entries: vec![
                json!({"id": "a1", "project": "tide-1", "service": "harbor", "time": "2026-12-01T10:00:00.5Z"}),
            ],
            groups: vec!["tide-1/gone".into()],
        };
        let said = range_summary(&facts, &focus, 10_000.0);
        assert!(!said.contains("not among these"), "{said}");
        assert!(
            said.contains("The last deploy before [a1]: 2026-11-30T10:00:00Z tide-1/harbor"),
            "{said}"
        );
    }

    #[test]
    fn a_read_that_stopped_says_from_when() {
        let said = |errors: Value| {
            let facts = json!({"since": "1d", "errors": errors,
                "volume": {"counted": false, "why": ""}, "deploys": {"deploys": []}});
            let focus = Focus {
                entries: vec![],
                groups: vec![],
            };
            range_summary(&facts, &focus, 10_000.0)
        };
        let cut = json!({"groups": [], "readFrom": {"tide-1": "2026-12-01T10:00:00Z"}});
        assert!(
            said(cut)
                .contains("tide-1 are of its newest errors only, back to 2026-12-01T10:00:00Z")
        );
        assert!(!said(json!({"groups": [], "readFrom": null})).contains("newest errors only"));
    }
}
