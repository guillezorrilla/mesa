//! Who may open a library's repository at GitHub, where its own people are found by name: a person or a team
//! of the organisation, and anyone else by a work email, which GitHub invites to the organisation.

use serde_json::{Value, json};

use crate::library::host::{Place, Refusal, clean};

/// What someone may do with the library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    Use,
    Change,
}

impl May {
    pub fn word(self) -> &'static str {
        match self {
            May::Use => "use",
            May::Change => "change",
        }
    }

    fn at_github(self) -> &'static str {
        match self {
            May::Use => "pull",
            May::Change => "push",
        }
    }
}

/// Someone at GitHub as a person sees them, and by the word that names them to Mesa.
pub struct Who {
    pub who: String,
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
}

impl Who {
    pub fn row(&self) -> Value {
        json!({"who": self.who, "kind": self.kind, "name": self.name, "detail": self.detail})
    }
}

/// Why nobody can say that someone is out.
pub(in crate::library) const NAMELESS: &str =
    "an open invitation there does not say whose it is, and may be theirs";
const FIND: &str = "query($org: String!, $text: String!) { organization(login: $org) { membersWithRole(first: 6, query: $text) { nodes { login name } } teams(first: 4, query: $text) { nodes { slug name members { totalCount } } } } }";

pub(in crate::library) fn person(login: &str, name: &Value) -> Who {
    let name = Some(clean(name)).filter(|name| !name.is_empty());
    Who {
        who: login.into(),
        kind: "person",
        detail: name.as_ref().map_or(String::new(), |_| login.into()),
        name: name.unwrap_or_else(|| login.into()),
    }
}

fn team(slug: &str, name: &Value, detail: String) -> Who {
    Who {
        who: format!("team:{slug}"),
        kind: "team",
        name: clean(name),
        detail,
    }
}

/// Whether `invitation` is of `login`, which GitHub takes in any case.
fn is_of(invitation: &Value, login: &str) -> bool {
    let theirs = invitation["login"].as_str();
    theirs.is_some_and(|theirs| theirs.eq_ignore_ascii_case(login))
}

/// `who` in the list of who was given it.
fn row(who: Who, can: &str, invited: bool) -> Value {
    let mut row = who.row();
    (row["can"], row["invited"]) = (json!(can), json!(invited));
    row
}

/// What the rights `v` let someone do.
fn can(v: &Value) -> &'static str {
    match (&v["admin"], &v["push"]) {
        (Value::Bool(true), _) => "manage",
        (_, Value::Bool(true)) => "change",
        _ => "use",
    }
}

/// What GitHub's word for a right lets someone do.
fn named(may: &str) -> Option<&'static str> {
    match may {
        "none" => None,
        "read" | "triage" => Some("use"),
        "admin" => Some("manage"),
        _ => Some("change"),
    }
}

impl Place {
    pub(super) fn org(&self, rest: &str) -> String {
        format!("orgs/{}{rest}", self.owner)
    }

    /// Whether an organisation owns it, and not one person's account.
    pub fn is_organisation(&self) -> Result<bool, Refusal> {
        let about = self.asked(&[&self.path("")], None)?;
        Ok(about["owner"]["type"] == "Organization")
    }

    /// The people and teams of the organisation that `text` finds.
    pub fn people_like(&self, text: &str) -> Result<Vec<Who>, Refusal> {
        let body = json!({"query": FIND, "variables": {"org": self.owner, "text": text}});
        let answer = self.asked(&["-X", "POST", "graphql"], Some(&body))?;
        let org = &answer["data"]["organization"];
        let all = |of: &str| org[of]["nodes"].as_array().cloned().unwrap_or_default();
        let people = all("membersWithRole");
        let people = people
            .iter()
            .filter_map(|p| Some(person(p["login"].as_str()?, &p["name"])));
        let teams = all("teams");
        let teams = teams.iter().filter_map(|t| {
            let many = t["members"]["totalCount"].as_u64().unwrap_or_default();
            let detail = format!(
                "Team, {many} {}",
                if many == 1 { "person" } else { "people" }
            );
            Some(team(t["slug"].as_str()?, &t["name"], detail))
        });
        Ok(people.chain(teams).collect())
    }

    /// Everyone who was given it by name, by team or by an invitation; not who has it by the
    /// organisation's own settings.
    pub fn given(&self) -> Result<Vec<Value>, Refusal> {
        let people = "{login, admin: .permissions.admin, push: .permissions.push}";
        let mut all: Vec<Value> = Vec::new();
        for p in self.rows("collaborators?affiliation=direct", people)? {
            let login = p["login"].as_str().unwrap_or_default();
            all.push(row(person(login, &Value::Null), can(&p), false));
        }
        let invitation = "{login: .invitee.login, may: .permissions, expired}";
        for p in self.rows("invitations", invitation)? {
            let login = p["login"].as_str().unwrap_or_default();
            let can = p["may"].as_str().and_then(named).unwrap_or("change");
            let mut row = row(person(login, &Value::Null), can, true);
            row["expired"] = json!(p["expired"] == true);
            all.push(row);
        }
        if !self.is_organisation()? {
            return Ok(all);
        }
        let teams = "{slug, name, admin: .permissions.admin, push: .permissions.push}";
        for t in self.rows("teams", teams)? {
            let slug = t["slug"].as_str().unwrap_or_default();
            all.push(row(team(slug, &t["name"], "Team".into()), can(&t), false));
        }
        // Only an owner may see them.
        let path = self.org("/invitations?per_page=100");
        let invited = self.asked(&[&path], None).unwrap_or_default();
        let mut can = None;
        for i in invited.as_array().into_iter().flatten() {
            let (Some(id), Some(_)) = (i["id"].as_u64(), i["email"].as_str()) else {
                continue;
            };
            let who = Who {
                who: format!("invitation:{id}"),
                kind: "email",
                name: clean(&i["email"]),
                detail: "Invited to your organization".into(),
            };
            let can = *can.get_or_insert_with(|| self.members_may().ok().flatten());
            all.push(row(who, can.unwrap_or("use"), true));
        }
        Ok(all)
    }

    pub fn is_member(&self, login: &str) -> Result<bool, Refusal> {
        let path = self.org(&format!("/members/{login}"));
        match self.host.api(&[&path], None) {
            Ok(_) => Ok(true),
            Err(refusal) if matches!(refusal.status, Some(302 | 404)) => Ok(false),
            Err(refusal) => Err(refusal),
        }
    }

    pub fn let_in(&self, login: &str, may: May) -> Result<(), Refusal> {
        let path = self.path(&format!("/collaborators/{login}"));
        let body = json!({"permission": may.at_github()});
        self.tell("PUT", &path, Some(&body))
    }

    fn team_path(&self, slug: &str) -> String {
        self.org(&format!("/teams/{slug}/repos/{}", self.repository()))
    }

    pub fn let_team_in(&self, slug: &str, may: May) -> Result<(), Refusal> {
        let body = json!({"permission": may.at_github()});
        let path = self.team_path(slug);
        self.tell("PUT", &path, Some(&body))
    }

    pub fn keep_team_out(&self, slug: &str) -> Result<(), Refusal> {
        let path = self.team_path(slug);
        self.tell("DELETE", &path, None)
    }

    fn invitations(&self) -> Result<Vec<Value>, Refusal> {
        self.rows("invitations", "{id, login: .invitee.login, expired}")
    }

    /// Ends the invitations of `login` and then their own right. `uninvited` says that an invitation
    /// ended, also when GitHub refuses what comes after.
    pub fn keep_login_out(&self, login: &str, uninvited: &mut bool) -> Result<(), Refusal> {
        for i in self.invitations()? {
            if let (true, Some(id)) = (is_of(&i, login), i["id"].as_u64()) {
                let path = self.path(&format!("/invitations/{id}"));
                self.tell("DELETE", &path, None)?;
                *uninvited = true;
            }
        }
        let path = self.path(&format!("/collaborators/{login}"));
        self.tell("DELETE", &path, None)
    }

    /// Whether an invitation of `login` is open; none when one is that does not say whose it is.
    pub fn is_invited(&self, login: &str) -> Result<Option<bool>, Refusal> {
        let mut open = self.invitations()?;
        open.retain(|i| i["expired"] != true);
        if open.iter().any(|i| is_of(i, login)) {
            return Ok(Some(true));
        }
        let all_named = open.iter().all(|i| i["login"].is_string());
        Ok(all_named.then_some(false))
    }

    /// What everyone in the organisation may do in its repositories; none when they may not open them.
    /// Where it does not say, only reading is taken for granted.
    pub fn members_may(&self) -> Result<Option<&'static str>, Refusal> {
        let about = self.asked(&[&self.org("")], None)?;
        let may = about["default_repository_permission"].as_str();
        Ok(may.map_or(Some("use"), named))
    }

    /// GitHub asked to invite `email` to the organisation.
    pub fn invite_email(&self, email: &str) -> Result<(), Refusal> {
        let body = json!({"email": email, "role": "direct_member"});
        let path = self.org("/invitations");
        self.tell("POST", &path, Some(&body))
    }

    pub fn uninvite_email(&self, id: u64) -> Result<(), Refusal> {
        let path = self.org(&format!("/invitations/{id}"));
        self.tell("DELETE", &path, None)
    }
}
