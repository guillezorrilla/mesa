//! Files chosen together: each is previewed, and one may use another by its path.
use super::linked::Files;
use super::{REQUEST_LIMIT, SOURCE_LIMIT, archive, read_in, specs};
use serde_json::{Value, json};

/// A path and its text, or why it could not be read.
pub(super) type Member = (String, Result<String, String>);

pub(super) const TOTAL: usize = 32 << 20;
/// JSON can write one character as six.
pub(in crate::api) const INPUT_LIMIT: u64 = 6 * TOTAL as u64;
const EXTENSION: &str =
    "Expected a JSON, YAML, RAML, Smithy, XML, JMX or cURL file. Nested archives are not opened.";

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Loose {
    files: Vec<LooseFile>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LooseFile {
    file: String,
    text: String,
}

/// A ZIP, its base64 text, or `{"files":[{"file":"api.yaml","text":"..."}]}`.
pub(in crate::api) fn preview(bytes: &[u8]) -> Result<Vec<Value>, &'static str> {
    if !bytes.starts_with(b"{") {
        return inventory(archive::members(bytes)?);
    }
    let input: Loose =
        serde_json::from_slice(bytes).map_err(|_| "Pipe a ZIP, or files with their text.")?;
    let sizes = input.files.iter().map(|f| f.text.len());
    if input.files.len() > 200
        || sizes.clone().any(|n| n > SOURCE_LIMIT)
        || sizes.sum::<usize>() > TOTAL
    {
        return Err("Choose up to 200 files, 8 MiB each and 32 MiB in total.");
    }
    let files = input.files.into_iter();
    inventory(files.map(|f| (f.file, Ok(f.text))).collect())
}

fn readable(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "json" | "yaml" | "yml" | "raml" | "smithy" | "curl" | "xml" | "jmx"
        )
    })
}

fn inventory(members: Vec<Member>) -> Result<Vec<Value>, &'static str> {
    let files = Files::new(&members);
    let mut parts = specs::assemble(&files);
    let mut output = TOTAL;
    let mut requests = 0;
    let mut previews = Vec::with_capacity(members.len());
    for (file, text) in &members {
        let read = match (text, parts.remove(file)) {
            (_, Some(assembled)) => assembled,
            (Err(reason), _) => Err(reason.clone()),
            (Ok(_), _) if !readable(file) => Err(EXTENSION.into()),
            (Ok(text), _) => read_in(text, file, &files),
        };
        if let Ok(data) = &read {
            let own = data.collections.iter().map(|c| c.requests.len());
            requests += own.sum::<usize>();
            if requests > REQUEST_LIMIT {
                return Err("Split the files into batches of at most 10000 requests.");
            }
        }
        previews.push(read);
    }
    // A file that is no definition of its own is a part when another one used it.
    for ((file, _), read) in members.iter().zip(&mut previews) {
        if read.is_err()
            && let Some(by) = files.user(file)
        {
            *read = Ok(specs::part(&by));
        }
    }
    // An environment may precede the collection that marks a key as private.
    let private: std::collections::BTreeSet<String> = previews
        .iter()
        .flatten()
        .flat_map(|data| data.credential_variables.iter().cloned())
        .collect();
    for data in previews.iter_mut().flatten() {
        let mut cleared = false;
        let rows = data.environments.iter_mut().flat_map(|e| &mut e.variables);
        for pair in rows.filter(|pair| private.contains(pair.key.trim())) {
            if !pair.value.is_empty() && !super::placeholder(&pair.value) {
                pair.value.clear();
                pair.enabled = false;
                cleared = true;
            }
        }
        if cleared {
            super::warn(
                &mut data.warnings,
                "Cleared variables used for credentials in this export. Relink them locally.",
            );
        }
    }
    let sources = previews
        .iter()
        .map(|read| read.as_ref().map(Into::into).unwrap_or_default())
        .collect();
    let references = super::index::reconcile(sources)?;
    let mut rows = Vec::with_capacity(previews.len());
    for (((file, _), read), references) in members.iter().zip(previews).zip(references) {
        let mut row = match read {
            Ok(data) => json!({"file":file,"data":data}),
            Err(error) => json!({"file":file,"error":error}),
        };
        if !references.is_empty() {
            row["data"]["references"] = json!(references);
        }
        output = output
            .checked_sub(row.to_string().len())
            .ok_or("The preview exceeds 32 MiB. Split the files.")?;
        rows.push(row);
    }
    Ok(rows)
}
