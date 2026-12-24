//! The account each source is signed in to, as `sources list` shows it, and the Atlassian
//! sites that sign-in reaches.

use serde_json::{Value, json};

use crate::sources::calls::{clickup, filled, github, linear, notion, nullish, text_of};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::{self, got, read_json};

/// notion.ts `me`: Mesa's bot in the workspace.
fn notion_me(s: &Sources) -> Got<Value> {
    notion(s, "/users/me", "Notion /users/me", None, |b| {
        let bot = &b["bot"];
        text_of(b, "id")
            && nullish(b, "name")
            && bot.is_object()
            && text_of(bot, "workspace_id")
            && nullish(bot, "workspace_name")
            && bot.get("owner").is_none_or(|o| {
                o.is_object()
                    && text_of(o, "type")
                    && o.get("user")
                        .is_none_or(|u| u.is_object() && nullish(u, "name"))
            })
    })
}

/// github.ts `githubUser`.
fn github_user(s: &Sources) -> Got<Value> {
    github(s, "/user", "GitHub /user", None, |b| {
        b.is_object()
            && b["id"].is_number()
            && text_of(b, "login")
            && nullish(b, "name")
            && nullish(b, "email")
    })
}

/// `SOURCES[id].sites`: the sites a token reaches (Atlassian's one row per id, `distinctSites`).
pub fn sites(s: &Sources, source: &str) -> Got<Vec<Value>> {
    let site = |id: &Value, name: &Value, url: String| json!({"id": id, "name": name, "url": url});
    Some(Ok(match source {
        "atlassian" => {
            let url = format!("{}/oauth/token/accessible-resources", jira::API);
            let response = got!(s.get("atlassian", &url));
            let all = got!(Some(read_json(
                response,
                "Atlassian accessible-resources",
                |b| {
                    b.as_array().is_some_and(|a| {
                        a.iter().all(|x| {
                            x.is_object()
                                && text_of(x, "id")
                                && text_of(x, "name")
                                && text_of(x, "url")
                        })
                    })
                }
            )));
            let mut out: Vec<Value> = Vec::new();
            for x in all.as_array()? {
                if !out.iter().any(|o| o["id"] == x["id"]) {
                    out.push(site(&x["id"], &x["name"], x["url"].as_str()?.to_owned()));
                }
            }
            out
        }
        "notion" => {
            let bot = got!(notion_me(s))["bot"].clone();
            let name = bot["workspace_name"].as_str().unwrap_or("Notion");
            vec![site(
                &bot["workspace_id"],
                &json!(name),
                "https://www.notion.so".into(),
            )]
        }
        "clickup" => {
            let body = got!(clickup(s, "/v2/team", "ClickUp /v2/team", None, |b| {
                b.is_object()
                    && b["teams"].as_array().is_some_and(|a| {
                        a.iter()
                            .all(|t| t.is_object() && text_of(t, "id") && text_of(t, "name"))
                    })
            }));
            let teams = body["teams"].as_array()?;
            teams
                .iter()
                .map(|t| {
                    let url = format!(
                        "https://app.clickup.com/{}",
                        t["id"].as_str().unwrap_or_default()
                    );
                    site(&t["id"], &t["name"], url)
                })
                .collect()
        }
        "linear" => {
            let data = got!(linear(
                s,
                "query Organization { organization { id name urlKey } }",
                json!({}),
                "Linear organization",
                |d| {
                    let o = &d["organization"];
                    d.is_object()
                        && o.is_object()
                        && text_of(o, "id")
                        && text_of(o, "name")
                        && text_of(o, "urlKey")
                }
            ));
            let o = &data["organization"];
            let url = format!("https://linear.app/{}", o["urlKey"].as_str()?);
            vec![site(&o["id"], &o["name"], url)]
        }
        "github" => {
            let login = got!(github_user(s))["login"].clone();
            let url = format!("https://github.com/{}", login.as_str()?);
            vec![site(&login, &login, url)]
        }
        _ => return None,
    }))
}

/// `SOURCES[id].account`: the signed-in account.
pub fn account(s: &Sources, source: &str) -> Got<Value> {
    match source {
        "atlassian" => jira::me(s),
        "notion" => {
            let me = got!(notion_me(s));
            let name = me["bot"]["owner"]["user"]["name"]
                .as_str()
                .or(me["name"].as_str())
                .unwrap_or("Notion");
            Some(Ok(json!({"id": me["id"], "name": name})))
        }
        "github" => {
            let user = got!(github_user(s));
            let id = crate::shared::formats::js_json::number(user["id"].as_f64()?).to_string();
            let mut out =
                json!({"id": id, "name": filled(&user, "name").or(user["login"].as_str())});
            if let Some(email) = filled(&user, "email") {
                out["email"] = json!(email);
            }
            Some(Ok(out))
        }
        "linear" => {
            let data = got!(linear(
                s,
                "query Viewer { viewer { id name email } }",
                json!({}),
                "Linear viewer",
                |d| {
                    let v = &d["viewer"];
                    d.is_object()
                        && v.is_object()
                        && text_of(v, "id")
                        && text_of(v, "name")
                        && nullish(v, "email")
                }
            ));
            let v = &data["viewer"];
            let mut out = json!({"id": v["id"], "name": v["name"]});
            if let Some(email) = filled(v, "email") {
                out["email"] = json!(email);
            }
            Some(Ok(out))
        }
        "clickup" => {
            let body = got!(clickup(s, "/v2/user", "ClickUp /v2/user", None, |b| {
                let u = &b["user"];
                b.is_object()
                    && u.is_object()
                    && u["id"].is_number()
                    && nullish(u, "username")
                    && nullish(u, "email")
            }));
            let u = &body["user"];
            let id = crate::shared::formats::js_json::number(u["id"].as_f64()?).to_string();
            let mut out = json!({"id": id, "name": filled(u, "username").or(filled(u, "email")).unwrap_or("ClickUp")});
            if let Some(email) = filled(u, "email") {
                out["email"] = json!(email);
            }
            Some(Ok(out))
        }
        _ => None,
    }
}
