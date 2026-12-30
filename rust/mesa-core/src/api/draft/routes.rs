//! Literal declarations only. Reduce them to the same input as a changed OpenAPI operation.
use super::{Request, Value, import, json};

pub(super) fn supported(path: &str) -> bool {
    matches!(
        path.rsplit_once('.').map(|(_, ext)| ext),
        Some("js" | "ts" | "cjs" | "mjs" | "mts" | "cts" | "py")
    )
}

// Skip comments, template strings and docstrings, including across lines.
fn lines(text: &str, python: bool) -> impl Iterator<Item = &str> {
    let mut end = "";
    text.lines().filter_map(move |line| {
        let inside = !end.is_empty();
        let mut rest = line.trim();
        let mut start = rest;
        while !rest.is_empty() {
            if !end.is_empty() {
                if rest.starts_with(end) {
                    rest = &rest[end.len()..];
                    end = "";
                } else {
                    if end != "*/" && rest.starts_with('\\') {
                        rest = &rest[1..];
                    }
                    rest = rest.get(rest.chars().next()?.len_utf8()..)?;
                }
                continue;
            }
            if (python && rest.starts_with('#')) || (!python && rest.starts_with("//")) {
                start = &start[..start.len() - rest.len()];
                break;
            }
            if !python && rest.starts_with("/*") {
                end = "*/";
                rest = &rest[2..];
            } else if python && (rest.starts_with("\"\"\"") || rest.starts_with("'''")) {
                end = &rest[..3];
                rest = &rest[3..];
            } else {
                if rest.starts_with(['\'', '"', '`']) {
                    end = &rest[..1];
                }
                rest = &rest[rest.chars().next()?.len_utf8()..];
            }
        }
        (!inside && !start.is_empty() && start.len() <= 4096).then_some(start)
    })
}

fn listener(line: &str) -> Option<u16> {
    let (name, args) = line.split_once('(')?;
    let value = match name.trim() {
        "app.listen" | "server.listen" | "fastify.listen" => {
            let first = args.trim_start();
            if let Some(object) = first.strip_prefix('{') {
                object
                    .trim_start()
                    .strip_prefix("port")?
                    .trim_start()
                    .strip_prefix(':')?
            } else {
                first
            }
        }
        "app.run" | "uvicorn.run" => args
            .split_once("port")?
            .1
            .trim_start()
            .strip_prefix('=')?
            .trim_start(),
        _ => return None,
    };
    let (port, _) = value.split_once([',', ')', '}'])?;
    port.trim().parse().ok().filter(|p| *p != 0)
}

fn kind(ty: &str) -> Option<&'static str> {
    match ty {
        "int" => Some("integer"),
        "str" | "string" | "uuid" | "path" => Some("string"),
        "float" => Some("number"),
        "bool" => Some("boolean"),
        _ => None,
    }
}

fn parameter(name: &str, location: &str, ty: &str) -> Value {
    json!({"name":name,"in":location,"required":true,"schema":{"type":ty}})
}

fn route(raw: &str, signature: &str) -> Option<(String, Vec<Value>)> {
    let mut path = String::new();
    let mut params = vec![];
    let arguments = signature
        .strip_prefix("async ")
        .unwrap_or(signature)
        .strip_prefix("def ")
        .and_then(|s| s.split_once('('))
        .and_then(|(_, s)| s.split_once(')'))
        .map_or("", |(args, _)| args);
    let fields = arguments.split(',').filter_map(|field| {
        let (name, ty) = field.split_once(':')?;
        Some((
            name.trim(),
            kind(ty.split('=').next()?.trim())?,
            !ty.contains('='),
        ))
    });
    for part in raw.strip_prefix('/')?.split('/') {
        path.push('/');
        let input = part
            .strip_prefix(':')
            .or_else(|| part.strip_prefix('{')?.strip_suffix('}'))
            .or_else(|| part.strip_prefix('<')?.strip_suffix('>'));
        if let Some(input) = input {
            let (name, ty) = match input.split_once(':') {
                Some((ty, name)) if part.starts_with('<') => (name, kind(ty)?),
                Some((name, ty)) => (name, kind(ty)?),
                None => (
                    input,
                    fields
                        .clone()
                        .find(|f| f.0 == input)
                        .map_or("string", |f| f.1),
                ),
            };
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return None;
            }
            path.push_str(&format!("{{{name}}}"));
            params.push(parameter(name, "path", ty));
        } else if !matches!(part, "." | "..")
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
        {
            path.push_str(part);
        } else {
            return None;
        }
    }
    for (name, ty, required) in fields {
        if required && !params.iter().any(|p| p["name"] == name) {
            params.push(parameter(name, "query", ty));
        }
    }
    (params.len() <= 64).then_some((path, params))
}

fn methods<'a>(method: &'a str, args: &'a str) -> Vec<&'a str> {
    if method != "route" {
        return vec![method];
    }
    let Some((_, list)) = args.split_once("methods") else {
        return vec!["get"];
    };
    let Some((values, _)) = list.split_once('[').and_then(|(_, s)| s.split_once(']')) else {
        return vec![];
    };
    values
        .split(',')
        .map(|v| v.trim().trim_matches(['\'', '"']))
        .collect()
}

pub(super) fn operations(
    file: &str,
    text: &str,
    key: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<Request>, String> {
    let python = file.ends_with(".py");
    let mut doc = json!({"openapi":"3.0.0","paths":{},
        "components":{"securitySchemes":{"bearer":{"type":"http","scheme":"bearer"}}}});
    let mut ports = std::collections::BTreeSet::new();
    let mut code = lines(text, python).peekable();
    let mut count = 0;
    let mut notes = std::collections::BTreeMap::new();
    while let Some(line) = code.next() {
        if let Some(port) = listener(line) {
            ports.insert(port);
        }
        let Some((call, args)) = line.split_once('(') else {
            continue;
        };
        let Some((owner, method)) = call.trim().split_once('.') else {
            continue;
        };
        let supported = match (python, owner) {
            (true, "@app" | "@router" | "@api" | "@bp") => true,
            (false, "app" | "router" | "server" | "fastify" | "api") => method != "route",
            _ => false,
        };
        if !supported {
            continue;
        }
        let args = args.trim_start();
        let Some(quote @ ('\'' | '"' | '`')) = args.chars().next() else {
            continue;
        };
        let Some((raw, tail)) = args[1..].split_once(quote) else {
            continue;
        };
        let tail = tail.trim_start();
        if !(tail.starts_with(',') || python && tail.starts_with(')')) {
            continue;
        }
        let signature = if python {
            code.peek().copied().unwrap_or_default()
        } else {
            ""
        };
        let Some((path, params)) = route(raw, signature) else {
            continue;
        };
        for verb in methods(method, tail) {
            let verb = verb.to_ascii_lowercase();
            if !matches!(
                verb.as_str(),
                "get" | "post" | "put" | "patch" | "delete" | "options" | "head"
            ) {
                continue;
            }
            count += 1;
            if count > 1000 {
                return Err("Over 1000 route declarations. Split the file.".into());
            }
            let mut note = "The route and its inputs are inferred.".to_owned();
            let status = tail.split([',', ')']).find_map(|field| {
                let (name, value) = field.split_once('=')?;
                if !python || name.trim() != "status_code" {
                    return None;
                }
                value
                    .trim()
                    .parse::<u16>()
                    .ok()
                    .filter(|n| (200..300).contains(n))
            });
            if status.is_none() {
                note.push_str(" Status 200 is assumed.");
            }
            let status = status.unwrap_or(200).to_string();
            let mut op = json!({"parameters":params,"responses":{(status):{}}});
            if matches!(verb.as_str(), "post" | "put" | "patch") {
                op["requestBody"] = json!({"content":{"application/json":{"example":{}}}});
                note.push_str(" The JSON body is an empty placeholder.");
                import::warn(
                    warnings,
                    "Body schema unknown. Replace the empty JSON example if needed.",
                );
            }
            if tail
                .split(',')
                .nth(1)
                .is_some_and(|v| matches!(v.trim(), "requireBearer" | "verifyJwt" | "verifyJWT"))
            {
                op["security"] = json!([{"bearer":[]}]);
            }
            // The name the generator gives an operation without a summary.
            notes.insert(format!("{} {path}", verb.to_ascii_uppercase()), note);
            doc["paths"][&path][&verb] = op;
        }
    }
    if count == 0 {
        return Ok(vec![]);
    }
    if ports.len() == 1
        && let Some(port) = ports.first()
    {
        doc["servers"] = json!([{"url":format!("http://localhost:{port}")}]);
        import::warn(
            warnings,
            "Inferred localhost from the listener. Verify the port.",
        );
    }
    import::warn(
        warnings,
        "Inferred routes and inputs. Check prefixes and authentication. Assumed status 200 unless declared.",
    );
    let mut requests = import::openapi::collection(&doc, warnings, Some(key))?.requests;
    for request in &mut requests {
        if let Some(note) = notes.remove(&request.name) {
            request.description = format!("{note} {}", request.description).trim_end().into();
        }
    }
    Ok(requests)
}
