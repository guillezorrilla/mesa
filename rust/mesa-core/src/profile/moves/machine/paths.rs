//! Where a folder of this Mac is on the machine.

use std::path::Path;

use serde_json::Value;

/// Folders of the Mac with theirs on the machine, the deepest first.
pub(super) struct Map {
    home: String,
    pairs: Vec<(String, String)>,
}

/// The part of `path` under `folder`, with its slash; empty for the folder itself.
fn under<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(folder)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

impl Map {
    /// `profile` is the profile's folder here and there. A project under the home folder keeps its place
    /// in it; another one gets a folder of its name there.
    pub fn new(
        (home, home_there): (&str, &str),
        (profile, profile_there): (&str, &str),
        projects: &[&str],
    ) -> Map {
        let mut pairs = vec![
            (home.to_owned(), home_there.to_owned()),
            (profile.to_owned(), profile_there.to_owned()),
        ];
        for path in projects.iter().filter(|path| under(path, home).is_none()) {
            let name = path.rsplit('/').find(|part| !part.is_empty());
            let name = name.unwrap_or("project");
            pairs.push(((*path).to_owned(), format!("{home_there}/{name}")));
        }
        // What a program writes down may be the folder's other name, as /private/tmp is for /tmp.
        let real: Vec<(String, String)> = pairs
            .iter()
            .filter_map(|(here, there)| {
                let real = Path::new(here).canonicalize().ok()?;
                let real = real.to_str()?.to_owned();
                (real != *here).then(|| (real, there.clone()))
            })
            .collect();
        pairs.extend(real);
        pairs.sort_by_key(|(here, _)| std::cmp::Reverse(here.len()));
        Map {
            home: home_there.to_owned(),
            pairs,
        }
    }

    /// `path` on the machine; none for one that is in none of the folders.
    pub fn path(&self, path: &str) -> Option<String> {
        let found =
            |(here, there): &(String, String)| Some(format!("{there}{}", under(path, here)?));
        self.pairs.iter().find_map(found)
    }

    /// `path` on the machine, from its home folder.
    pub fn rel(&self, path: &str) -> Option<String> {
        let there = self.path(path)?;
        let rel = under(&there, &self.home)?.strip_prefix('/')?;
        Some(rel.to_owned())
    }

    /// Changes every text in `value` that is a path of this Mac.
    pub fn value(&self, value: &mut Value) {
        match value {
            Value::String(text) => {
                if let Some(there) = self.path(text) {
                    *text = there;
                }
            }
            Value::Array(all) => all.iter_mut().for_each(|v| self.value(v)),
            Value::Object(all) => all.values_mut().for_each(|v| self.value(v)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_path_keeps_its_place_under_the_home_folder() {
        let map = Map::new(
            ("/Users/otter", "/home/otter"),
            ("/Users/otter/.mesa/default", "/srv/mesa/default"),
            &["/Users/otter/src/tide", "/Volumes/reef/two words; touch x"],
        );
        let to = |path: &str| map.path(path);
        assert_eq!(
            to("/Users/otter/src/tide/a").unwrap(),
            "/home/otter/src/tide/a"
        );
        assert_eq!(
            to("/Users/otter/.mesa/default/worktrees/x").unwrap(),
            "/srv/mesa/default/worktrees/x"
        );
        assert_eq!(
            to("/Volumes/reef/two words; touch x/a").unwrap(),
            "/home/otter/two words; touch x/a"
        );
        assert_eq!(to("/Users/otters/a"), None);
        assert_eq!(to("/opt/x"), None);
        assert_eq!(map.rel("/Users/otter/src/tide").unwrap(), "src/tide");
        assert_eq!(map.rel("/Users/otter/.mesa/default/x"), None);
        let mut value = json!({"cwd": "/Users/otter/src/tide", "n": [1, "see /Users/otter/x"]});
        map.value(&mut value);
        assert_eq!(
            value,
            json!({"cwd": "/home/otter/src/tide", "n": [1, "see /Users/otter/x"]})
        );
    }
}
