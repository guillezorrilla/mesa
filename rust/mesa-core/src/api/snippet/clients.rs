//! Render only the already redacted fields.
use super::{Language, Template};
use serde_json::json;

pub(super) fn render(
    t: Template,
    language: Language,
    notes: &mut Vec<&'static str>,
) -> Result<String, String> {
    let url = json!(t.url);
    let method = json!(t.method);
    let body = "{{body}}";
    match language {
        Language::Fetch => {
            if t.body && matches!(t.method, "GET" | "HEAD") {
                return Err("Fetch cannot send this body. Choose cURL.".into());
            }
            notes.push("Fetch may merge repeated headers or omit browser-controlled headers.");
            let mut options = json!({"method":method,"headers":t.headers,"redirect":"manual","credentials":"omit"});
            if t.body {
                options["body"] = json!(body);
            }
            Ok(format!(
                "const response = await fetch({url}, {options:#});\nconsole.log(await response.text());"
            ))
        }
        Language::Python => {
            let mut fields = String::new();
            for (key, value) in t.headers {
                fields.push_str(&format!("        {}: {},\n", json!(key), json!(value)));
            }
            let data = if t.body {
                format!("    data=b\"{body}\",\n")
            } else {
                String::new()
            };
            Ok(format!(
                "import requests\n\nresponse = requests.request(\n    {method}, {url},\n    headers={{\n{fields}    }},\n{data}    allow_redirects=False, timeout=30,\n)\nprint(response.text)"
            ))
        }
        Language::Swift => {
            notes.push("URLSession can combine headers, attach cookies and follow redirects.");
            let mut lines = vec![
                "import Foundation".to_string(),
                format!("guard let url = URL(string: {url}) else {{ throw URLError(.badURL) }}"),
                "var request = URLRequest(url: url)".into(),
                format!("request.httpMethod = {method}"),
            ];
            for (key, value) in t.headers {
                lines.push(format!(
                    "request.addValue({}, forHTTPHeaderField: {})",
                    json!(value),
                    json!(key)
                ));
            }
            if t.body {
                lines.push(format!("request.httpBody = Data(\"{body}\".utf8)"));
            }
            lines.push("let (data, _) = try await URLSession.shared.data(for: request)".into());
            Ok(lines.join("\n"))
        }
        Language::Http => {
            let parsed =
                url::Url::parse(&t.url).map_err(|_| "Use an absolute URL to export HTTP.")?;
            use url::Position::{AfterPort, BeforeHost, BeforePath};
            let mut lines = vec![
                format!("{} {} HTTP/1.1", t.method, &parsed[BeforePath..]),
                format!("Host: {}", &parsed[BeforeHost..AfterPort]),
            ];
            for (key, value) in t.headers {
                lines.push(format!("{key}: {value}"));
            }
            if t.body {
                notes.push("Set Content-Length after replacing the body.");
            }
            lines.push(String::new());
            lines.push(if t.body { body.into() } else { String::new() });
            Ok(lines.join("\r\n"))
        }
        Language::Curl => unreachable!(),
    }
}
