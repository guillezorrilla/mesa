//! A Playwright test from calls Mesa watched a browser make: open the same page, then expect the
//! same API calls with the same statuses and fields. Mesa writes it and never runs it.
use super::{Collection, Example, Request};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns::secret_in;
use serde_json::{Value, json};
use std::fmt::Write;
use url::Url;

struct Page {
    path: String,
    status: u16,
    calls: Vec<Value>,
    writes: Vec<String>,
}

fn media(example: &Example) -> &str {
    let named = |name: &&super::Pair| name.key.eq_ignore_ascii_case("content-type");
    example
        .response_headers
        .iter()
        .find(named)
        .map_or("", |row| row.value.as_str())
}

/// Top-level names of the answer, or of its first item. Values can be private or change.
fn fields(body: &str) -> Vec<String> {
    let body: Value = serde_json::from_str(body).unwrap_or_default();
    let item = body.as_array().map_or(Some(&body), |items| items.first());
    let names = item.and_then(Value::as_object).into_iter().flatten();
    names
        .map(|(name, _)| name.clone())
        .filter(|name| name.len() <= 128 && secret_in(name.as_bytes()).is_none())
        .take(20)
        .collect()
}

fn pages(requests: &[Request]) -> Result<(String, Vec<Page>), Failure> {
    let mut origin: Option<url::Origin> = None;
    let mut pages: Vec<Page> = vec![];
    // The page the browser is on, which it may open again.
    let mut current = None;
    for (request, example) in requests
        .iter()
        .filter_map(|r| Some((r, r.examples.first()?)))
    {
        // A saved URL with variables has no address a browser can open.
        let Ok(url) = Url::parse(&request.url) else {
            continue;
        };
        if !matches!(url.scheme(), "http" | "https") || secret_in(url.path().as_bytes()).is_some() {
            continue;
        }
        if origin.get_or_insert_with(|| url.origin()) != &url.origin() {
            return Err(Failure::usage("Use calls to one origin."));
        }
        let path = url.path().to_owned();
        let media = media(example);
        if request.method == "GET" && media.starts_with("text/html") {
            let status = match example.status {
                // The test's browser has nothing cached.
                304 => 200,
                // A browser goes on to where a redirect leads, and that page is captured too.
                300..400 => continue,
                status => status,
            };
            let known = pages.iter().position(|page| page.path == path);
            current = Some(known.unwrap_or(pages.len()));
            if known.is_none() {
                pages.push(Page {
                    path,
                    status,
                    calls: vec![],
                    writes: vec![],
                });
            }
            continue;
        }
        let Some(page) = current.and_then(|at: usize| pages.get_mut(at)) else {
            continue;
        };
        if request.method != "GET" {
            page.writes.push(format!("{} {path}", request.method));
        } else if media.contains("json") && !page.calls.iter().any(|call| call["path"] == path) {
            page.calls.push(json!({"path":path,"status":example.status,
                "fields":fields(&example.response_body)}));
        }
    }
    let origin = origin.map(|o| o.ascii_serialization());
    match origin {
        Some(origin) if !pages.is_empty() => Ok((origin, pages)),
        _ => Err(Failure::usage(
            "No page was captured. Capture traffic while a browser opens your app at the capture address.",
        )),
    }
}

pub(super) fn command(source: &str) -> Result<(Value, String), Failure> {
    let collection: Collection = serde_json::from_str(source)
        .map_err(|_| Failure::usage("Pipe one API Studio collection on stdin."))?;
    let (origin, pages) = pages(&collection.requests)?;
    let mut code = format!(
        "// Written by Mesa from calls it captured. Review it, then run it with Playwright.
// BASE_URL chooses the app under test.
import {{ expect, type Page, test }} from '@playwright/test';

const base = process.env.BASE_URL ?? {};

type Call = {{ path: string; status: number; fields: string[] }};

async function opens(page: Page, path: string, status: number, calls: Call[]) {{
  const answers = calls.map((call) =>
    page.waitForResponse(
      (answer) =>
        answer.request().method() === 'GET' && new URL(answer.url()).pathname === call.path,
      {{ timeout: 10_000 }},
    ),
  );
  const [opened, ...seen] = await Promise.all([page.goto(new URL(path, base).href), ...answers]);
  expect(opened?.status(), path).toBe(status);
  for (const [i, call] of calls.entries()) {{
    expect(seen[i].status(), call.path).toBe(call.status);
    if (!call.fields.length) continue;
    const body = await seen[i].json();
    const item = Array.isArray(body) ? body[0] : body;
    expect(Object.keys(item ?? {{}}), call.path).toEqual(expect.arrayContaining(call.fields));
  }}
}}
",
        json!(origin)
    );
    for page in &pages {
        write!(
            code,
            "\ntest({}, async ({{ page }}) => {{\n  await opens(page, {}, {}, [\n",
            json!(format!("opens {}", page.path)),
            json!(page.path),
            page.status
        )
        .unwrap();
        for call in &page.calls {
            writeln!(
                code,
                "    {{ path: {}, status: {}, fields: {} }},",
                call["path"], call["status"], call["fields"]
            )
            .unwrap();
        }
        code.push_str("  ]);\n");
        // A URL path is encoded, so it cannot end the comment.
        for call in &page.writes {
            writeln!(
                code,
                "  // Captured after an action: {call}. Add the action and what it changes."
            )
            .unwrap();
        }
        code.push_str("});\n");
    }
    let calls: usize = pages.iter().map(|page| page.calls.len()).sum();
    Ok((
        json!({"code":code,"pages":pages.len(),"calls":calls}),
        code.clone(),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::Settings;
    use super::command;
    use serde_json::{Value, json};

    fn call(method: &str, path: &str, media: &str, body: &str) -> Value {
        let url = format!("http://127.0.0.1:3000{path}");
        json!({"id":path,"name":path,"method":method,"url":url,"folder":"",
            "description":"","headers":[],"body":"","settings":Settings::default(),
            "examples":[{"id":"e","name":"Seen","method":method,"url":url,"status":200,
                "responseHeaders":[{"key":"Content-Type","value":media,"enabled":true,"description":""}],
                "responseBody":body}]})
    }

    fn write(requests: &[Value]) -> Result<(Value, String), crate::cli::output::Failure> {
        command(&json!({"id":"c","name":"Captured","description":"","variables":[],"requests":requests}).to_string())
    }

    #[test]
    fn a_captured_page_expects_its_calls() {
        let (data, code) = write(&[
            call("GET", "/", "text/html; charset=utf-8", "<p>"),
            call("GET", "/app.js", "text/javascript", ""),
            call(
                "GET",
                "/api/ships?at=1",
                "application/json",
                r#"[{"id":7,"it's":"Kelp"}]"#,
            ),
            call("GET", "/api/ships?at=2", "application/json", "[]"),
            call("POST", "/api/dock", "application/json", "{}"),
        ])
        .unwrap();
        assert_eq!((&data["pages"], &data["calls"]), (&json!(1), &json!(1)));
        assert!(code.contains(r#"{ path: "/api/ships", status: 200, fields: ["id","it's"] },"#));
        assert!(code.contains("Captured after an action: POST /api/dock."));
        assert!(!code.contains("Kelp") && !code.contains("app.js"), "{code}");
        assert!(write(&[call("GET", "/api/ships", "application/json", "[]")]).is_err());
    }

    #[test]
    fn calls_belong_to_the_page_that_made_them() {
        let mut moved = call("GET", "/old", "text/html", "");
        moved["examples"][0]["status"] = json!(302);
        let (_, code) = write(&[
            moved,
            call("GET", "/", "text/html", ""),
            call("GET", "/about", "text/html", ""),
            call("GET", "/", "text/html", ""),
            call("GET", "/api/news", "application/json", "{}"),
        ])
        .unwrap();
        assert!(!code.contains("/old"), "{code}");
        let (home, about) = code.split_once("\"opens /about\"").unwrap();
        assert!(home.contains("/api/news") && !about.contains("/api/news"));
    }
}
