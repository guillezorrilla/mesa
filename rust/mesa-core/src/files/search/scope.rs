//! Where a search looks: the globs a person writes, as git pathspecs.

use std::path::Path;

/// `within` and `not` each hold a glob, or several with commas between. One that is a path of the
/// checkout is that file or folder; one without a slash is a name at any depth.
pub fn pathspecs(root: &str, within: Option<&str>, not: Option<&str>) -> Vec<String> {
    let of = |globs: Option<&str>, prefix: &str| -> Vec<String> {
        split(root, globs.unwrap_or_default())
            .iter()
            .flat_map(|glob| specs(root, glob))
            .map(|(magic, pattern)| format!(":({prefix}{magic}){pattern}"))
            .collect()
    };
    [of(within, ""), of(not, "exclude,")].concat()
}

/// A path whose own name holds a comma is one glob.
fn split<'a>(root: &str, globs: &'a str) -> Vec<&'a str> {
    let clean = |glob: &'a str| {
        let glob = glob.trim();
        glob.strip_prefix("./")
            .unwrap_or(glob)
            .trim_end_matches('/')
    };
    if exists(root, clean(globs)) {
        return vec![clean(globs)];
    }
    let each = globs.split(',').map(clean);
    each.filter(|glob| !glob.is_empty()).collect()
}

fn exists(root: &str, path: &str) -> bool {
    !path.is_empty() && std::fs::symlink_metadata(Path::new(root).join(path)).is_ok()
}

fn specs(root: &str, glob: &str) -> Vec<(&'static str, String)> {
    if exists(root, glob) {
        return vec![("literal", glob.to_owned())];
    }
    let at = match glob.contains('/') {
        true => glob.to_owned(),
        false => format!("**/{glob}"),
    };
    // A folder's name stands for all that is in it.
    let inside = format!("{at}/**");
    vec![("glob", at), ("glob", inside)]
}

#[cfg(test)]
mod tests {
    use super::pathspecs;

    #[test]
    fn a_path_is_taken_as_it_is_and_a_name_at_any_depth() {
        let root = std::env::temp_dir().join(format!("mesa-scope-{}", std::process::id()));
        std::fs::create_dir_all(root.join("a, [b]")).unwrap();
        let of = |within, not| pathspecs(root.to_str().unwrap(), within, not);
        assert_eq!(of(Some("./a, [b]/"), None), [":(literal)a, [b]"]);
        assert_eq!(
            of(Some("src/*.ts"), Some("oak, ")),
            [
                ":(glob)src/*.ts",
                ":(glob)src/*.ts/**",
                ":(exclude,glob)**/oak",
                ":(exclude,glob)**/oak/**"
            ]
        );
        assert!(of(None, Some("")).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
