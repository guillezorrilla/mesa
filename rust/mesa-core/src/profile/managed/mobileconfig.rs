//! The configuration profile that device management takes: the settings of a Managed config in the form
//! Apple gives one, for the whole Mac. What is made is read back as a Mac reads what is delivered.

use plist::{Dictionary, Value as Plist};
use serde_json::{Map, Value};

use super::{Managed, file, keys};

/// The preference domain, which is the app's bundle id.
const DOMAIN: &str = "com.guillezorrilla.mesa";
const FORCED: &str = "mcx_preference_settings";

/// How a made profile is known to device management.
pub(crate) struct Label<'a> {
    /// As its list shows it.
    pub name: &'a str,
    /// The same each time, so a new file takes the place of the one before it.
    pub id: &'a str,
    /// New each time: Jamf refuses a file with one it has.
    pub uuids: [&'a str; 2],
}

/// The file with `settings`, a tree by key, or what is wrong with them.
pub(crate) fn made(label: &Label, settings: &Map<String, Value>) -> Result<Vec<u8>, String> {
    let tree = Value::Object(settings.clone());
    let forced = dictionary([(FORCED, plist_of(&tree)?)]);
    let domain = dictionary([("Forced", Plist::Array(vec![forced]))]);
    let id = format!("{DOMAIN}.company.{}", label.id);
    let payload = |kind: &str, id: String, uuid: &str, content: Plist| {
        [
            ("PayloadType", text(kind)),
            ("PayloadVersion", Plist::Integer(1.into())),
            ("PayloadIdentifier", text(&id)),
            ("PayloadUUID", text(uuid)),
            ("PayloadDisplayName", text(label.name)),
            ("PayloadContent", content),
        ]
    };
    let [outer, inner] = label.uuids;
    let inside = payload(
        "com.apple.ManagedClient.preferences",
        format!("{id}.settings"),
        inner,
        dictionary([(DOMAIN, domain)]),
    );
    let content = Plist::Array(vec![dictionary(inside)]);
    let whole = payload("Configuration", id, outer, content);
    // The user's channel puts the file where Mesa does not read it.
    let whole = dictionary(whole.into_iter().chain([("PayloadScope", text("System"))]));
    let bytes = xml(&whole)?;
    let back = delivered(&bytes)?;
    if back != *settings {
        return Err("the file does not read back as it was made".into());
    }
    keys::sorted(back)?;
    Ok(bytes)
}

/// Whether `bytes` is a file `made` made.
pub(crate) fn is_ours(bytes: &[u8]) -> bool {
    delivered(bytes).is_ok()
}

/// The settings `tree` as a Managed config, for one who only looks: no rule is asked of it.
pub(crate) fn as_managed(tree: Map<String, Value>) -> Result<Managed, String> {
    keys::sorted(tree)
}

/// The settings that a Mac given the profile `bytes` has.
fn delivered(bytes: &[u8]) -> Result<Map<String, Value>, String> {
    let other = "is not a configuration profile for Mesa";
    let whole = Plist::from_reader(std::io::Cursor::new(bytes)).map_err(|_| other)?;
    let settings = || {
        let payload = whole.as_dictionary()?.get("PayloadContent")?.as_array()?;
        let content = payload.first()?.as_dictionary()?.get("PayloadContent")?;
        let domain = content.as_dictionary()?.get(DOMAIN)?.as_dictionary()?;
        let forced = domain.get("Forced")?.as_array()?.first()?;
        forced.as_dictionary()?.get(FORCED)
    };
    file::settings(file::top(&xml(settings().ok_or(other)?)?)?)
}

fn xml(value: &Plist) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let done = value.to_writer_xml(&mut bytes);
    done.map(|()| bytes)
        .map_err(|_| "the property list cannot be written".into())
}

fn text(text: &str) -> Plist {
    Plist::String(text.to_owned())
}

fn dictionary<'a>(fields: impl IntoIterator<Item = (&'a str, Plist)>) -> Plist {
    let fields = fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value));
    Plist::Dictionary(fields.collect::<Dictionary>())
}

fn plist_of(value: &Value) -> Result<Plist, String> {
    Ok(match value {
        Value::Bool(b) => Plist::Boolean(*b),
        Value::String(s) => text(s),
        Value::Number(n) => match n.as_i64() {
            Some(n) => Plist::Integer(n.into()),
            None => Plist::Real(n.as_f64().unwrap_or_default()),
        },
        Value::Array(items) => Plist::Array(items.iter().map(plist_of).collect::<Result<_, _>>()?),
        Value::Object(fields) => {
            let fields = fields.iter().map(|(k, v)| Ok((k.clone(), plist_of(v)?)));
            Plist::Dictionary(fields.collect::<Result<Dictionary, String>>()?)
        }
        Value::Null => return Err("a setting has no value".into()),
    })
}
