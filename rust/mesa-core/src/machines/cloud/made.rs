//! What Mesa makes at a cloud for one machine, written down in the machine's entry before the cloud is asked: so a
//! run that was cut off can be gone on with, or deleted, and nothing there is out of sight.

use serde_json::{Value, json};

use super::Cloud;
use crate::cli::output::Failure;
use crate::shared::hash::hex;

/// The part that comes next. Nothing that costs is asked for before `Create`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    Network,
    Create,
    Connect,
    Install,
}

impl At {
    pub const ALL: [At; 4] = [At::Network, At::Create, At::Connect, At::Install];

    pub fn id(self) -> &'static str {
        match self {
            At::Network => "network",
            At::Create => "create",
            At::Connect => "connect",
            At::Install => "install",
        }
    }
}

/// Where a machine will be, as the person chose it.
pub struct Place {
    pub account: String,
    pub project: String,
    pub billing: Option<String>,
    pub project_made: bool,
    pub zone: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// The id of the cloud.
    pub cloud: &'static str,
    /// The account that made it, and that reaches and deletes it.
    pub account: String,
    /// What holds it there: a project at Google, the account's number at Amazon, a subscription at Microsoft.
    pub project: String,
    /// The billing account of a project that Mesa makes for this machine; none in one the person had.
    pub billing: Option<String>,
    /// That project is there.
    pub project_made: bool,
    pub zone: String,
    /// Random, and in the name or a label of each thing made: what bears it is Mesa's.
    pub mark: String,
    /// None once it is a machine like any other.
    pub at: Option<At>,
    /// The cloud's own ids, once it said them.
    pub instance: Option<String>,
    pub disk: Option<String>,
    /// Its address, or the last one: one the person kept there costs by itself.
    pub address: Option<String>,
    /// The person said yes to a rule of others that reaches SSH.
    pub open: bool,
}

/// What an option of a cloud's program holds here: nothing a shell, `ssh` or a list of options reads.
pub fn plain(word: &str) -> bool {
    (1..=254).contains(&word.len())
        && !word.starts_with('-')
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.@+:".contains(&b))
}

impl Made {
    /// One of which nothing is there yet, with a new mark.
    pub fn new(cloud: &'static str, place: Place) -> Result<Made, Failure> {
        Ok(Made {
            cloud,
            account: place.account,
            project: place.project,
            billing: place.billing,
            project_made: place.project_made,
            zone: place.zone,
            mark: hex(&crate::shared::random::bytes::<6>()?),
            at: Some(At::Network),
            instance: None,
            disk: None,
            address: None,
            open: false,
        })
    }

    pub fn cloud(&self) -> &'static dyn Cloud {
        super::known(self.cloud).expect("an entry has a cloud that Mesa knows")
    }

    /// What its network, that one's part and rule, and its disk are called.
    pub fn named(&self) -> String {
        format!("mesa-{}", self.mark)
    }

    /// None for an entry that was changed by hand to something Mesa did not write.
    pub fn read(value: &Value) -> Option<Made> {
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        // One of before the other clouds is Google's.
        let cloud = value["id"].as_str().unwrap_or("google");
        let made = Made {
            cloud: super::known(cloud)?.words().id,
            account: text("account")?,
            project: text("project")?,
            billing: text("billing"),
            project_made: value["projectMade"] == true,
            zone: text("zone")?,
            mark: text("mark")?,
            at: match value.get("at") {
                None => None,
                Some(at) => Some(At::ALL.into_iter().find(|known| *at == known.id())?),
            },
            instance: text("instance"),
            disk: text("disk"),
            address: text("address"),
            open: value["open"] == true,
        };
        let more = [&made.billing, &made.instance, &made.disk, &made.address];
        let words = [&made.account, &made.project, &made.zone, &made.mark];
        let fine = words
            .into_iter()
            .chain(more.into_iter().flatten())
            .all(|word| plain(word));
        fine.then_some(made)
    }

    pub fn json(&self) -> Value {
        let mut data = json!({
            "id": self.cloud,
            "account": self.account,
            "project": self.project,
            "zone": self.zone,
            "mark": self.mark,
        });
        for (key, value) in [
            ("billing", &self.billing),
            ("instance", &self.instance),
            ("disk", &self.disk),
            ("address", &self.address),
        ] {
            if let Some(value) = value {
                data[key] = json!(value);
            }
        }
        for (key, on) in [("projectMade", self.project_made), ("open", self.open)] {
            if on {
                data[key] = json!(true);
            }
        }
        if let Some(at) = self.at {
            data["at"] = json!(at.id());
        }
        data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_reads_back_and_one_with_other_words_in_it_does_not() {
        let made = Made {
            cloud: "google",
            account: "otter@tide.example".into(),
            project: "mesa-machine-0a1b2c3d".into(),
            billing: Some("0A1B2C-3D4E5F-0A1B2C".into()),
            project_made: true,
            zone: "us-central1-a".into(),
            mark: "0a1b2c3d4e5f".into(),
            at: Some(At::Create),
            instance: None,
            disk: Some("42".into()),
            address: None,
            open: false,
        };
        assert_eq!(Made::read(&made.json()), Some(made.clone()));
        for (key, value) in [
            ("project", "x --zone=y"),
            ("zone", "-x"),
            ("at", "later"),
            ("id", "reef"),
        ] {
            let mut data = made.json();
            data[key] = json!(value);
            assert_eq!(Made::read(&data), None, "{key}");
        }
    }
}
