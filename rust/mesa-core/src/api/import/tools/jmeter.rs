//! JMeter test plans. Threads, loops and timers are left behind: only the requests come over.
use super::xml::{attribute, child, children, content, named};
use super::{Found, Read, Value, collection, json, raw_body, row, script, sign_in, text};
use std::collections::HashMap;
use sxd_document::dom::Element;

/// What the elements around a sampler add to it.
#[derive(Clone, Default)]
struct Scope {
    headers: Vec<Value>,
    defaults: HashMap<String, String>,
    signed: bool,
    /// Steps and assertions run for each sampler beside them.
    events: Vec<Value>,
}

pub(super) fn read(root: Element<'_>) -> Read {
    let mut found = Found::default();
    let mut variables = vec![];
    let tree = child(root, "hashTree").ok_or("This test plan is empty.")?;
    let plan = child(tree, "TestPlan");
    if let Some(defined) = plan.and_then(|plan| property(plan, "TestPlan.user_defined_variables")) {
        variables.extend(arguments(defined).into_iter().map(|a| a.row));
    }
    let mut items = vec![];
    for inside in named(tree, "hashTree") {
        items.extend(walk(inside, &Scope::default(), &mut variables, &mut found));
    }
    let name = plan.map_or("JMeter test plan", |plan| attribute(plan, "testname"));
    for pair in &mut variables {
        super::rewrite(pair, &template);
    }
    found
        .collections
        .push(collection("", name, "", variables, items));
    Ok(found)
}

/// A `hashTree` lists each element followed by the tree of what is inside it.
fn pairs(tree: Element<'_>) -> Vec<(Element<'_>, Option<Element<'_>>)> {
    let mut found: Vec<(Element<'_>, Option<Element<'_>>)> = vec![];
    for child in children(tree) {
        if child.name().local_part() == "hashTree" {
            if let Some(last) = found.last_mut() {
                last.1 = Some(child);
            }
        } else {
            found.push((child, None));
        }
    }
    found
}

fn property<'a>(element: Element<'a>, name: &str) -> Option<Element<'a>> {
    children(element).find(|child| attribute(*child, "name") == name)
}

fn setting(element: Element<'_>, name: &str) -> String {
    property(element, name).map(content).unwrap_or_default()
}

struct Argument {
    row: Value,
    /// The value is sent as written.
    raw: bool,
}

fn arguments(element: Element<'_>) -> Vec<Argument> {
    property(element, "Arguments.arguments")
        .into_iter()
        .flat_map(children)
        .map(|one| Argument {
            row: row(
                &setting(one, "Argument.name"),
                &setting(one, "Argument.value"),
                true,
            ),
            raw: setting(one, "HTTPArgument.always_encode") == "false",
        })
        .collect()
}

fn walk(
    tree: Element<'_>,
    above: &Scope,
    variables: &mut Vec<Value>,
    found: &mut Found,
) -> Vec<Value> {
    let mut scope = above.clone();
    let nodes: Vec<_> = pairs(tree)
        .into_iter()
        .filter(|(node, _)| {
            let on = attribute(*node, "enabled") != "false";
            if !on {
                found.omit("Disabled elements", 1);
            }
            on
        })
        .collect();
    // Settings reach every sampler beside them, whatever the order.
    for (node, _) in &nodes {
        match node.name().local_part() {
            "HeaderManager" => scope.headers = super::headers(&scope.headers, &headers(*node)),
            "Arguments" => variables.extend(arguments(*node).into_iter().map(|a| a.row)),
            "AuthManager" => scope.signed = true,
            name if runs(name) => scope.events.push(event(*node)),
            "ConfigTestElement" if attribute(*node, "guiclass") == "HttpDefaultsGui" => {
                for key in ["protocol", "domain", "port", "path"] {
                    let value = setting(*node, &format!("HTTPSampler.{key}"));
                    if !value.is_empty() {
                        scope.defaults.insert(key.into(), value);
                    }
                }
            }
            _ => {}
        }
    }
    let mut items = vec![];
    for (node, inside) in nodes {
        match node.name().local_part() {
            "HTTPSamplerProxy" | "HTTPSampler" | "HTTPSampler2" => {
                if !sampler(node, inside, &scope, &mut items, found) {
                    break;
                }
            }
            "HeaderManager" | "Arguments" | "AuthManager" => {}
            name if runs(name) => {}
            "ConfigTestElement" if attribute(node, "guiclass") == "HttpDefaultsGui" => {}
            "ThreadGroup"
            | "SetupThreadGroup"
            | "PostThreadGroup"
            | "GenericController"
            | "TransactionController"
            | "LoopController"
            | "OnceOnlyController" => {
                if matches!(node.name().local_part(), "ThreadGroup" | "LoopController") {
                    found.omit("Threads and loops", 1);
                }
                if let Some(inside) = inside {
                    let inner = walk(inside, &scope, variables, found);
                    items.push(json!({"name":attribute(node, "testname"),"item":inner}));
                }
            }
            "ResultCollector" => found.omit("Listeners", 1),
            "CookieManager" | "CacheManager" => found.omit("Cookie and cache managers", 1),
            name if name.ends_with("Timer") => found.omit("Timers", 1),
            name if name.ends_with("Controller") => {
                found.omit("Conditional controllers and their requests", 1)
            }
            _ => found.omit("Other JMeter elements", 1),
        }
    }
    items
}

fn headers(manager: Element<'_>) -> Vec<Value> {
    property(manager, "HeaderManager.headers")
        .into_iter()
        .flat_map(children)
        .map(|one| {
            row(
                &setting(one, "Header.name"),
                &setting(one, "Header.value"),
                true,
            )
        })
        .collect()
}

/// A step JMeter runs around each sampler it reaches.
fn runs(name: &str) -> bool {
    ["PreProcessor", "PostProcessor", "Assertion", "Extractor"]
        .iter()
        .any(|kind| name.ends_with(kind))
}

fn event(step: Element<'_>) -> Value {
    match step.name().local_part() {
        "ResponseAssertion" => assertion(step),
        name => script(
            if name.contains("Pre") {
                "prerequest"
            } else {
                "test"
            },
            &format!("JMeter runs {name} here."),
        ),
    }
}

/// False once the import is as large as it may be.
fn sampler(
    node: Element<'_>,
    inside: Option<Element<'_>>,
    scope: &Scope,
    items: &mut Vec<Value>,
    found: &mut Found,
) -> bool {
    let mut above = scope.headers.clone();
    let mut signed = scope.signed;
    let mut events = scope.events.clone();
    for (step, _) in inside.map(pairs).unwrap_or_default() {
        if attribute(step, "enabled") == "false" {
            continue;
        }
        match step.name().local_part() {
            "HeaderManager" => above = super::headers(&above, &headers(step)),
            "AuthManager" => signed = true,
            "ResultCollector" => {}
            name if name.ends_with("Timer") => {}
            _ => events.push(event(step)),
        }
    }
    let url = location(node, scope);
    if !super::fits(found, &url, &above) {
        return false;
    }
    let method = setting(node, "HTTPSampler.method");
    let method = if method.is_empty() { "GET" } else { &method };
    let (url, body) = payload(node, method, &url);
    let mut request = json!({"method":method,"header":above,"url":url,"body":body});
    if signed {
        request["auth"] = sign_in("unsupported", json!({}));
    }
    let mut item = json!({"name":attribute(node, "testname"),"event":events,"request":request});
    super::finish(&mut item, &[], &template);
    items.push(item);
    true
}

fn location(node: Element<'_>, scope: &Scope) -> String {
    let part = |key: &str| {
        let own = setting(node, &format!("HTTPSampler.{key}"));
        if own.trim().is_empty() {
            scope.defaults.get(key).cloned().unwrap_or_default()
        } else {
            own.trim().to_owned()
        }
    };
    let path = part("path");
    if path.starts_with("http://") || path.starts_with("https://") {
        return path;
    }
    let (protocol, domain, port) = (part("protocol"), part("domain"), part("port"));
    let protocol = if protocol.is_empty() {
        "http"
    } else {
        &protocol
    };
    let port = if port.is_empty() {
        port
    } else {
        format!(":{port}")
    };
    let slash = if path.is_empty() || path.starts_with('/') {
        ""
    } else {
        "/"
    };
    format!("{protocol}://{domain}{port}{slash}{path}")
}

/// Arguments go in the URL or the body, as JMeter decides by method and files.
fn payload(node: Element<'_>, method: &str, url: &str) -> (Value, Value) {
    let arguments: Vec<Argument> = property(node, "HTTPsampler.Arguments")
        .map(arguments)
        .unwrap_or_default();
    if setting(node, "HTTPSampler.postBodyRaw") == "true" {
        let sent: String = arguments.iter().map(|a| text(&a.row["value"])).collect();
        let trimmed = sent.trim_start();
        let media = if trimmed.starts_with('<') {
            "xml"
        } else if trimmed.starts_with(['{', '[']) {
            "json"
        } else {
            "text"
        };
        return (json!({"raw":url}), raw_body(&sent, media));
    }
    let mut rows: Vec<Value> = arguments
        .into_iter()
        .map(|mut one| {
            if one.raw {
                // Written encoded already. Mesa encodes it again when it sends.
                for key in ["key", "value"] {
                    let written = format!("v={}", text(&one.row[key]).replace('&', "%26"));
                    let read = url::form_urlencoded::parse(written.as_bytes()).next();
                    one.row[key] = json!(read.map(|(_, value)| value.into_owned()));
                }
            }
            one.row
        })
        .collect();
    let files: Vec<Element<'_>> = property(node, "HTTPsampler.Files")
        .and_then(|files| property(files, "HTTPFileArgs.files"))
        .into_iter()
        .flat_map(children)
        .collect();
    let body = if matches!(method, "GET" | "DELETE" | "HEAD" | "OPTIONS") {
        return (json!({"raw":url,"query":rows}), Value::Null);
    } else if let [file] = files[..]
        && setting(file, "File.paramname").is_empty()
    {
        json!({"mode":"file","file":{"src":setting(file, "File.path")}})
    } else if !files.is_empty() || setting(node, "HTTPSampler.DO_MULTIPART_POST") == "true" {
        rows.extend(files.into_iter().map(|file| {
            json!({"key":setting(file, "File.paramname"),"type":"file","src":setting(file, "File.path")})
        }));
        json!({"mode":"formdata","formdata":rows})
    } else if rows.is_empty() {
        Value::Null
    } else {
        json!({"mode":"urlencoded","urlencoded":rows})
    };
    (json!({"raw":url}), body)
}

/// A check for one status code converts. JMeter's own name for the list has the typo.
fn assertion(step: Element<'_>) -> Value {
    let strings: Vec<String> = property(step, "Asserion.test_strings")
        .into_iter()
        .flat_map(children)
        .map(content)
        .collect();
    let plain = matches!(
        setting(step, "Assertion.test_type").as_str(),
        "1" | "2" | "8" | "16"
    );
    if plain
        && setting(step, "Assertion.test_field") == "Assertion.response_code"
        && let [one] = &strings[..]
        && let Some(code) = super::status_code(one)
    {
        return super::status_test(code);
    }
    script("test", "JMeter runs another response assertion here.")
}

/// `${name}` as `{{name}}`. Functions need JMeter.
fn template(text: &str) -> (String, bool) {
    super::variables(text, "${", "}", |name| {
        super::plain(name).filter(|name| !name.starts_with("__"))
    })
}
