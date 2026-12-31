//! SoapUI projects. ReadyAPI saves one-file projects in the same format.
use super::xml::{attribute, child, children, content, named, value};
use super::{Found, Read, Value, collection, json, raw_body, row, sign_in, text};
use sxd_document::dom::Element;

const HEADERS: &str = "com.eviware.soapui.impl.wsdl.WsdlRequest@request-headers";

pub(super) fn read(root: Element<'_>) -> Read {
    let mut found = Found::default();
    let mut items = vec![];
    let (mut suites, mut mocks) = (0, 0);
    for part in children(root) {
        match part.name().local_part() {
            "interface" => {
                let requests = interface(part, &mut found);
                items.push(json!({"name":attribute(part, "name"),"item":requests}));
            }
            "testSuite" => {
                suites += named(part, "testCase")
                    .map(|case| named(case, "testStep").count().max(1))
                    .sum::<usize>();
            }
            "mockService" | "restMockService" => mocks += 1,
            _ => {}
        }
    }
    found.omit("Test case steps", suites);
    found.omit("Mock services", mocks);
    let variables = child(root, "properties")
        .into_iter()
        .flat_map(|all| named(all, "property"))
        .map(|one| row(&value(one, "name"), &template(&value(one, "value")).0, true))
        .collect();
    found.collections.push(collection(
        attribute(root, "id"),
        attribute(root, "name"),
        &value(root, "description"),
        variables,
        items,
    ));
    Ok(found)
}

fn interface(interface: Element<'_>, found: &mut Found) -> Vec<Value> {
    let endpoint = child(interface, "endpoints")
        .map(|all| value(all, "endpoint"))
        .unwrap_or_default();
    let mut items = vec![];
    for operation in named(interface, "operation") {
        for call in named(operation, "call") {
            let new = attribute(interface, "soapVersion") == "1_2";
            let action = attribute(operation, "action");
            let mut headers = headers(call);
            let mut add = |key: &str, value: String| {
                if !headers
                    .iter()
                    .any(|h| text(&h["key"]).eq_ignore_ascii_case(key))
                {
                    headers.push(row(key, &value, true));
                }
            };
            if new {
                let action = if action.is_empty() {
                    String::new()
                } else {
                    format!(";action=\"{action}\"")
                };
                add(
                    "Content-Type",
                    format!("application/soap+xml;charset=UTF-8{action}"),
                );
            } else {
                add("Content-Type", "text/xml;charset=UTF-8".into());
                add("SOAPAction", format!("\"{action}\""));
            }
            let request = Request {
                name: format!(
                    "{} - {}",
                    attribute(operation, "name"),
                    attribute(call, "name")
                ),
                method: "POST",
                url: base(call, &endpoint),
                headers,
                query: vec![],
                paths: vec![],
                body: raw_body(&value(call, "request"), "xml"),
            };
            if !request.push(call, &mut items, found) {
                return items;
            }
        }
    }
    let path = attribute(interface, "basePath")
        .trim_matches('/')
        .to_owned();
    for resource in named(interface, "resource") {
        self::resource(resource, &path, &[], &endpoint, &mut items, found);
    }
    items
}

fn base(call: Element<'_>, endpoint: &str) -> String {
    let own = value(call, "endpoint");
    let chosen = if own.trim().is_empty() {
        endpoint
    } else {
        &own
    };
    chosen.trim().trim_end_matches('/').to_owned()
}

/// A parameter that a resource or method declares: its name, where it goes and its value.
type Declared = (String, String, String);

fn declared(node: Element<'_>) -> Vec<Declared> {
    let all = child(node, "parameters").into_iter();
    all.flat_map(|all| named(all, "parameter"))
        .map(|one| {
            let set = value(one, "value");
            let set = if set.is_empty() {
                value(one, "default")
            } else {
                set
            };
            (value(one, "name"), value(one, "style"), set)
        })
        .collect()
}

fn resource(
    node: Element<'_>,
    above: &str,
    inherited: &[Declared],
    endpoint: &str,
    items: &mut Vec<Value>,
    found: &mut Found,
) {
    let part = attribute(node, "path").trim_matches('/');
    let path = [above, part]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    let parameters = [inherited, &declared(node)].concat();
    // What a deep tree repeats is charged as it grows.
    let size = parameters
        .iter()
        .map(|p| p.0.len() + p.2.len())
        .sum::<usize>()
        + path.len();
    if let Err(error) = found.budget.request(size) {
        found.over = Some(error);
        return;
    }
    for method in named(node, "method") {
        let parameters = [&parameters[..], &declared(method)].concat();
        for call in named(method, "request") {
            if !rest(method, call, &path, &parameters, endpoint).push(call, items, found) {
                return;
            }
        }
    }
    for child in named(node, "resource") {
        resource(child, &path, &parameters, endpoint, items, found);
        if found.over.is_some() {
            return;
        }
    }
}

fn rest<'a>(
    method: Element<'a>,
    call: Element<'a>,
    path: &str,
    declared: &[Declared],
    endpoint: &str,
) -> Request<'a> {
    let set: Vec<(&str, &str)> = child(call, "parameters")
        .into_iter()
        .flat_map(|all| named(all, "entry"))
        .map(|entry| (attribute(entry, "key"), attribute(entry, "value")))
        .collect();
    let mut headers = headers(call);
    let (mut query, mut paths) = (vec![], vec![]);
    let mut route = path.to_owned();
    for (name, style, default) in declared {
        let given = set.iter().rev().find(|(key, _)| key == name);
        let value = given.map_or(default.as_str(), |(_, value)| value);
        match style.as_str() {
            "TEMPLATE" => {
                route = route.replace(&format!("{{{name}}}"), &format!(":{name}"));
                paths.push(row(name, value, true));
            }
            // SoapUI leaves out a header or query row without a value.
            _ if value.is_empty() => {}
            "HEADER" => headers.push(row(name, value, true)),
            _ => query.push(row(name, value, true)),
        }
    }
    let media = attribute(call, "mediaType");
    let sent = value(call, "request");
    let body = if attribute(call, "postQueryString") == "true" {
        json!({"mode":"urlencoded","urlencoded":std::mem::take(&mut query)})
    } else if sent.is_empty() {
        Value::Null
    } else {
        raw_body(&sent, media)
    };
    let url = format!("{}/{route}", base(call, endpoint));
    Request {
        name: format!(
            "{} - {}",
            attribute(method, "name"),
            attribute(call, "name")
        ),
        method: attribute(method, "method"),
        url: url.trim_end_matches('/').to_owned(),
        headers,
        query,
        paths,
        body,
    }
}

struct Request<'a> {
    name: String,
    method: &'a str,
    url: String,
    headers: Vec<Value>,
    query: Vec<Value>,
    paths: Vec<Value>,
    body: Value,
}

impl Request<'_> {
    /// False once the import is as large as it may be.
    fn push(self, call: Element<'_>, items: &mut Vec<Value>, found: &mut Found) -> bool {
        if !super::fits(found, &self.url, &self.headers) {
            return false;
        }
        found.omit("Assertions", named(call, "assertion").count());
        found.omit("Attachments", named(call, "attachment").count());
        let mut url = json!({"raw":self.url,"query":self.query});
        url["variable"] = self.paths.into();
        let mut request = json!({"method":self.method,"header":self.headers,"url":url,
            "description":value(call, "description"),"body":self.body});
        if let Some(auth) = auth(call) {
            request["auth"] = auth;
        }
        let mut item = json!({"id":attribute(call, "id"),"name":self.name,"request":request});
        super::finish(&mut item, &[], &template);
        items.push(item);
        true
    }
}

/// Request headers are a small XML text inside a setting.
fn headers(call: Element<'_>) -> Vec<Value> {
    let setting = child(call, "settings")
        .into_iter()
        .flat_map(|all| named(all, "setting"))
        .find(|one| attribute(*one, "id") == HEADERS);
    let Some(Ok(package)) = setting.map(|one| super::xml::parse(&content(one))) else {
        return vec![];
    };
    let Ok(root) = super::xml::root(&package) else {
        return vec![];
    };
    std::iter::once(root)
        .chain(children(root))
        .filter(|entry| !attribute(*entry, "key").is_empty())
        .map(|entry| row(attribute(entry, "key"), attribute(entry, "value"), true))
        .collect()
}

fn auth(call: Element<'_>) -> Option<Value> {
    let credentials = child(call, "credentials")?;
    let kind = value(credentials, "authType");
    match kind.as_str() {
        "No Authorization" => None,
        "" | "Global HTTP Settings" | "Preemptive" if value(credentials, "username").is_empty() => {
            None
        }
        "" | "Global HTTP Settings" | "Preemptive" | "Basic" => Some(sign_in("basic", json!({}))),
        "NTLM" => Some(sign_in("ntlm", json!({}))),
        _ => Some(sign_in("unsupported", json!({}))),
    }
}

/// `${#Project#host}` as `{{host}}`. Scripts and values of other steps need SoapUI.
fn template(text: &str) -> (String, bool) {
    super::variables(text, "${", "}", |name| match name.strip_prefix('#') {
        Some(scoped) => {
            let (scope, name) = scoped.split_once('#')?;
            matches!(scope, "Project" | "Env" | "Global" | "System").then_some(())?;
            super::plain(name)
        }
        None => super::plain(name),
    })
}
