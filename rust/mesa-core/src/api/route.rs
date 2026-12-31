//! A route pattern beside a path. A greedy parameter, `{key+}`, takes every segment up to what
//! follows it, as Smithy and API Gateway write it.
use super::investigate::parameter;

fn greedy(part: &str) -> bool {
    parameter(part) && part.trim_end_matches('}').trim_end().ends_with('+')
}

/// Each part of the pattern with what it stands for, or none when their lengths differ.
pub(super) fn aligned<'a>(pattern: &'a str, path: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    let parts: Vec<&str> = pattern.split('/').collect();
    let count = path.split('/').count();
    let Some(at) = parts.iter().position(|part| greedy(part)) else {
        return (count == parts.len()).then(|| parts.into_iter().zip(path.split('/')).collect());
    };
    let after = parts.len() - at - 1;
    let taken = count.checked_sub(at + after).filter(|taken| *taken > 0)?;
    // Slashes inside the greedy part stay in it.
    let mut rest = path.splitn(at + 1, '/');
    let mut found: Vec<&str> = rest.by_ref().take(at).collect();
    let rest = rest.next()?;
    let end = rest
        .match_indices('/')
        .map(|(index, _)| index)
        .nth(taken - 1)
        .unwrap_or(rest.len());
    found.push(&rest[..end]);
    found.extend(rest[end..].split('/').skip(1));
    Some(parts.into_iter().zip(found).collect())
}

/// A greedy value as path segments. A dot segment would climb to another route.
pub(super) fn segments(value: &str) -> Result<String, String> {
    if value.is_empty() || value.split('/').any(|part| matches!(part, "." | "..")) {
        return Err("A greedy path value needs text, without a . or .. segment.".into());
    }
    let encoded = |part| crate::shared::net::http::form_encode(part).replace('+', "%20");
    Ok(value.split('/').map(encoded).collect::<Vec<_>>().join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_greedy_part_takes_what_the_others_leave() {
        let one = |pattern, path| {
            aligned(pattern, path).map(|rows| rows.iter().map(|row| row.1).collect::<Vec<_>>())
        };
        assert_eq!(one("/{a}/{b+}", "/x/y/z"), Some(vec!["", "x", "y/z"]));
        assert_eq!(
            one("/{b+}/tags", "/x/y/tags"),
            Some(vec!["", "x/y", "tags"])
        );
        assert_eq!(one("/{{b+}}", "/x"), Some(vec!["", "x"]));
        assert_eq!(one("/{b+}/tags", "/tags"), None);
        assert_eq!(one("/{b}", "/x/y"), None);
        assert_eq!(segments("a b/c?d/+").unwrap(), "a%20b/c%3Fd/%2B");
        assert!(segments("a/../b").is_err() && segments("").is_err());
    }
}
