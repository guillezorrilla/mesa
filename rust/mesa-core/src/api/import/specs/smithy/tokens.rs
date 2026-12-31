//! The words, texts and signs of a Smithy file, each with its line.

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Token {
    Word(String),
    Text(String),
    Number(String),
    Sign(char),
    Doc(String),
}

pub(super) fn tokens(source: &str) -> Result<Vec<(usize, Token)>, String> {
    let mut out = vec![];
    let mut line = 1;
    let mut rest = source;
    while let Some(c) = rest.chars().next() {
        let at = line;
        let mut used = c.len_utf8();
        if c == '\n' {
            line += 1;
        } else if let Some(text) = rest.strip_prefix("//") {
            let end = text.find('\n').unwrap_or(text.len());
            used = 2 + end;
            if let Some(doc) = text[..end].strip_prefix('/') {
                out.push((at, Token::Doc(doc.trim().into())));
            }
        } else if let Some(text) = rest.strip_prefix("\"\"\"") {
            let end = text
                .find("\"\"\"")
                .ok_or(format!("Close the text on line {at}."))?;
            line += text[..end].matches('\n').count();
            used = end + 6;
            out.push((at, Token::Text(text[..end].trim().into())));
        } else if c == '"' {
            let mut escaped = false;
            let end = rest[1..]
                .find(|c| {
                    let closes = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    closes
                })
                .ok_or(format!("Close the text on line {at}."))?;
            used = end + 2;
            line += rest[..used].matches('\n').count();
            let text = rest[..used].replace('\n', "\\n");
            let text = serde_json::from_str(&text)
                .map_err(|_| format!("Cannot read the text on line {at}."))?;
            out.push((at, Token::Text(text)));
        } else if c.is_ascii_alphabetic() || c == '_' {
            used = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || "_.#$".contains(c)))
                .unwrap_or(rest.len());
            out.push((at, Token::Word(rest[..used].into())));
        } else if c.is_ascii_digit() || c == '-' {
            used = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || "+-.".contains(c)))
                .unwrap_or(rest.len());
            out.push((at, Token::Number(rest[..used].into())));
        } else if "{}[]():=@$".contains(c) {
            out.push((at, Token::Sign(c)));
        } else if !(c.is_whitespace() || c == ',') {
            return Err(format!("Cannot read line {at} of this Smithy file."));
        }
        rest = &rest[used..];
    }
    Ok(out)
}
