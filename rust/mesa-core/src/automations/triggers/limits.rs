//! The limits of a `pr` rule: who opened its pull request, a label on it and the branch it goes into. Each
//! that the rule names must hold.

use std::path::Path;

use serde_json::{Value, json};

use crate::automations::triggers::forges::forge_of;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The keys of a rule that limit it.
pub(crate) const LIMITS: [&str; 3] = ["author", "label", "into"];

/// A name without what tells an app's account apart: `app/renovate`, `renovate[bot]` and `@renovate` are one.
fn bare(name: &str) -> String {
    let name = name.trim().trim_start_matches('@');
    let name = name.strip_prefix("app/").unwrap_or(name);
    let name = name.strip_suffix("[bot]").unwrap_or(name);
    name.to_lowercase()
}

/// What a rule can limit `pr` by, as its provider lists it: the names of who opened it with the one people
/// see first, its labels and its target branch.
pub(super) fn facts(provider: &str, pr: &Value) -> Value {
    let author = &pr["author"];
    if provider == "github" {
        // gh gives the labels as a list, GraphQL as nodes.
        let labels = pr["labels"].as_array().or(pr["labels"]["nodes"].as_array());
        let labels = labels.into_iter().flatten().map(|label| &label["name"]);
        // Not the display name, which anyone can set to anything.
        let by = author["login"].as_str().map(bare);
        return json!({"by": Vec::from_iter(by), "labels": labels.collect::<Vec<_>>(), "into": pr["baseRefName"]});
    }
    let names = ["display_name", "nickname", "account_id"];
    let by = names.iter().filter_map(|key| author[key].as_str());
    json!({"by": by.collect::<Vec<_>>(), "labels": [], "into": pr["destination"]["branch"]["name"]})
}

/// Whether a pull request with these `facts` is within the limits of `rule`.
pub(super) fn within(rule: &Value, facts: &Value) -> bool {
    let has = |key: &str, limit: &str, same: &dyn Fn(&str) -> String| {
        let Some(limit) = rule[limit].as_str() else {
            return true;
        };
        let all = facts[key].as_array().into_iter().flatten();
        let mut all = all.filter_map(Value::as_str);
        all.any(|one| same(one) == same(limit))
    };
    has("by", "author", &bare)
        && has("labels", "label", &|label| label.to_lowercase())
        && rule["into"]
            .as_str()
            .is_none_or(|into| facts["into"] == into)
}

/// Whether the pull requests of `provider` have labels.
pub(super) fn has_labels(provider: &str) -> bool {
    provider != "bitbucket"
}

/// Refuses a `rule` of `project` that asks for a label where pull requests have none.
pub(crate) fn checked(call: &Call, rule: &Value, project: &str) -> Result<(), Failure> {
    if rule.get("label").is_none() {
        return Ok(());
    }
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
    let entry = registry.iter().find(|entry| entry["name"] == project);
    match forge_of(entry.and_then(|entry| entry["path"].as_str())) {
        Some((provider, _)) if !has_labels(provider) => Err(Failure::usage(format!(
            "{project} is on Bitbucket, whose pull requests have no labels: limit the rule by author or target branch"
        ))),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_a_rule_names_must_hold() {
        let github = json!({"author": {"login": "app/renovate", "name": "rosa"}, "baseRefName": "main",
            "labels": [{"name": "Urgent"}]});
        let bitbucket = json!({"author": {"display_name": "Rosa Tide", "nickname": "rosa"},
            "destination": {"branch": {"name": "main"}}});
        for (provider, pr, rule, holds) in [
            ("github", &github, json!({}), true),
            (
                "github",
                &github,
                json!({"author": "renovate[bot]", "label": "urgent", "into": "main"}),
                true,
            ),
            ("github", &github, json!({"author": "rosa"}), false),
            (
                "github",
                &github,
                json!({"author": "renovate", "label": "later"}),
                false,
            ),
            ("github", &github, json!({"into": "Main"}), false),
            (
                "bitbucket",
                &bitbucket,
                json!({"author": "rosa tide", "into": "main"}),
                true,
            ),
            ("bitbucket", &bitbucket, json!({"author": "@rosa"}), true),
            ("bitbucket", &bitbucket, json!({"label": "urgent"}), false),
        ] {
            assert_eq!(
                within(&rule, &facts(provider, pr)),
                holds,
                "{provider} {rule}"
            );
        }
    }
}
