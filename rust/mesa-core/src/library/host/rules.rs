//! The rules at the host that make a second person approve everything on the main branch, administrators
//! included, and keep each mark where it is (docs/spikes/org-repo.md, lock one). A library starts only
//! where the host has them in force.

use serde_json::{Value, json};

use crate::library::host::{Account, Host, Place, Refusal};
use crate::library::way::Way;

const MAIN: &str = "Mesa library: a second person for every change";
const MARKS: &str = "Mesa library: marks stay as they are";
const BELOW: &str = "Mesa library: nothing below a mark";

fn ruleset(name: &str, on: (&str, &[&str]), enforcement: &str, rules: Value) -> Value {
    json!({
        "name": name, "target": on.0, "enforcement": enforcement, "bypass_actors": [],
        "conditions": {"ref_name": {"include": on.1, "exclude": []}}, "rules": rules,
    })
}

/// One approval for every change of the main branch, which nobody rewrites. How it is merged is the
/// company's, but where people sign: there each commit stays as it was signed.
fn main_rules(way: Way, enforcement: &str) -> Value {
    let mut review = json!({
        "required_approving_review_count": 1, "dismiss_stale_reviews_on_push": true,
        "require_last_push_approval": true, "require_code_owner_review": false,
        "required_review_thread_resolution": false,
    });
    let mut rules = vec![
        json!({"type": "deletion"}),
        json!({"type": "non_fast_forward"}),
    ];
    if way == Way::Signed {
        review["allowed_merge_methods"] = json!(["rebase"]);
        rules.push(json!({"type": "required_linear_history"}));
    }
    rules.push(json!({"type": "pull_request", "parameters": review}));
    ruleset(
        MAIN,
        ("branch", &["refs/heads/main"]),
        enforcement,
        json!(rules),
    )
}

impl Place {
    /// `<owner>/<name>`.
    pub fn repository(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    pub(super) fn path(&self, rest: &str) -> String {
        format!("repos/{}{rest}", self.repository())
    }

    pub(super) fn asked(&self, args: &[&str], body: Option<&Value>) -> Result<Value, Refusal> {
        let text = self.host.api(args, body)?;
        serde_json::from_str(&text).map_err(|_| self.host.unread())
    }

    /// `asked` for a change whose answer nobody reads.
    pub(super) fn tell(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(), Refusal> {
        self.host.api(&["-X", method, path], body).map(|_| ())
    }

    /// The path of the owner: this person's own account, or the organisation.
    fn owners(&self, me: &Account, rest: &str) -> String {
        if self.owner.eq_ignore_ascii_case(&me.login) {
            format!("user{rest}")
        } else {
            self.org(rest)
        }
    }

    /// The name of the company's plan, when this person may see it.
    pub fn plan(&self, me: &Account) -> Option<String> {
        let about = self.asked(&[&self.owners(me, "")], None).ok()?;
        about["plan"]["name"].as_str().map(str::to_owned)
    }

    /// The private repository there, made when there is none; an empty one from an earlier try is taken.
    pub fn repository_for(&self, me: &Account, way: Way) -> Result<(), String> {
        if self.host == Host::Bitbucket {
            return self.made_at_bitbucket();
        }
        let settings = match way {
            Way::PullRequests => json!({"name": self.name, "private": true}),
            Way::Signed => json!({
            "name": self.name, "private": true, "has_issues": false, "has_projects": false,
            "has_wiki": false, "allow_merge_commit": false, "allow_squash_merge": false,
            "allow_rebase_merge": true, "delete_branch_on_merge": true,
            }),
        };
        match self.asked(&[&self.path("")], None) {
            Ok(about) if about["private"] != true => {
                return Err(format!(
                    "{}/{} is there and is not private",
                    self.owner, self.name
                ));
            }
            Ok(_) => {}
            Err(refusal) if refusal.status == Some(404) => {
                let path = self.owners(me, "/repos");
                let made = self.asked(&["-X", "POST", &path], Some(&settings));
                made.map_err(|r| format!("GitHub did not make the repository: {}", r.said))?;
                return Ok(());
            }
            Err(refusal) => return Err(refusal.said),
        }
        // GitHub answers 409 for one without a commit.
        match self.host.api(&[&self.path("/commits?per_page=1")], None) {
            Err(refusal) if refusal.status == Some(409) => Ok(()),
            Err(refusal) => Err(refusal.said),
            Ok(_) => Err(format!(
                "{}/{} has files already; give another name with --repository",
                self.owner, self.name
            )),
        }
    }

    /// Whether nobody without an invitation can read it.
    pub fn is_private(&self) -> Result<bool, Refusal> {
        if self.host == Host::Bitbucket {
            return self.is_private_at_bitbucket();
        }
        Ok(self.asked(&[&self.path("")], None)?["private"] == true)
    }

    /// The host asked to ask for an approval; whether it does then, and what it said when it did not.
    pub fn ask_approval(&self) -> (bool, String) {
        // A person sets it there: twg cannot.
        if self.host == Host::Bitbucket {
            return (
                self.asks_approval().is_ok_and(|asks| asks == Some(true)),
                String::new(),
            );
        }
        let path = self.path("/rulesets");
        let rules = main_rules(Way::PullRequests, "active");
        let made = self.asked(&["-X", "POST", &path], Some(&rules));
        let said = made.err().map_or(String::new(), |refusal| refusal.said);
        (
            self.asks_approval().is_ok_and(|asks| asks == Some(true)),
            said,
        )
    }

    /// The rules made, the one for the main branch not in force yet, as the first version has to get
    /// there: its id. A plan that has no rules for private repositories fails here.
    pub fn prepare_rules(&self) -> Result<u64, Refusal> {
        let marks = json!([{"type": "deletion"}, {"type": "update"}, {"type": "non_fast_forward"}]);
        let below = json!([{"type": "creation"}]);
        let all = [
            ruleset(
                MARKS,
                ("tag", &["refs/tags/approved-*", "refs/tags/roles-*"]),
                "active",
                marks,
            ),
            ruleset(
                BELOW,
                (
                    "tag",
                    &["refs/tags/approved-*/**/*", "refs/tags/roles-*/**/*"],
                ),
                "active",
                below,
            ),
            main_rules(Way::Signed, "disabled"),
        ];
        let path = self.path("/rulesets");
        let there = self.asked(&[&path], None)?;
        let id = |name: &Value| {
            let rows = there.as_array().into_iter().flatten();
            rows.clone()
                .find(|r| r["name"] == *name)
                .and_then(|r| r["id"].as_u64())
        };
        let mut last = 0;
        for rules in all {
            let made = match id(&rules["name"]) {
                Some(id) => self.asked(&["-X", "PUT", &format!("{path}/{id}")], Some(&rules))?,
                None => self.asked(&["-X", "POST", &path], Some(&rules))?,
            };
            last = made["id"].as_u64().unwrap_or_default();
        }
        Ok(last)
    }

    /// The main branch's rules put in force, and read back: what is not so, or nothing.
    pub fn enforce(&self, id: u64) -> Result<(), String> {
        let path = self.path(&format!("/rulesets/{id}"));
        let said = |r: Refusal| format!("GitHub did not put the rules in force: {}", r.said);
        let rules = main_rules(Way::Signed, "active");
        self.asked(&["-X", "PUT", &path], Some(&rules))
            .map_err(said)?;
        let set = self.asked(&[&path], None).map_err(said)?;
        let nobody = set["bypass_actors"].as_array().is_some_and(Vec::is_empty);
        if set["enforcement"] != "active" || !nobody {
            return Err("GitHub lets someone past the rule for a second person".into());
        }
        let rules = self
            .asked(&[&self.path("/rules/branches/main")], None)
            .map_err(said)?;
        let rules: Vec<&Value> = rules.as_array().into_iter().flatten().collect();
        let review = |r: &&&Value| r["type"] == "pull_request" && r["ruleset_id"] == id;
        let review = rules.iter().find(review).map(|r| &r["parameters"]);
        let asks = review.is_some_and(|p| {
            p["required_approving_review_count"].as_u64() >= Some(1)
                && p["dismiss_stale_reviews_on_push"] == true
                && p["require_last_push_approval"] == true
        });
        let kept = ["deletion", "non_fast_forward"];
        let kept = kept
            .iter()
            .all(|kind| rules.iter().any(|r| r["type"] == **kind));
        if asks && kept {
            Ok(())
        } else {
            Err("GitHub does not ask a second person for every change of the main branch".into())
        }
    }
}
