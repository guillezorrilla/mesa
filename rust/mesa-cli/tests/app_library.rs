//! `mesa library` against a git repository on this Mac in the company host's place: joining, taking
//! approved versions, and each way round the approval of docs/spikes/org-repo.md refused.

use crate::common;

use common::company::{ADA, BO, CY, Company, EVE, GH_ME, SKILL, skill};
use common::touch::Touch;
use serde_json::{Value, json};

#[test]
fn a_profile_joins_takes_what_is_approved_and_leaves() {
    let company = Company::new();
    let link = company.invitation(&company.start);
    let asked = company.mesa(&["library", "join", &link]);
    assert_eq!(asked["joined"], false);
    assert_eq!(asked["repository"], "github.com/lantern-cove/library");
    assert_eq!(
        (&asked["owner"], &asked["admins"]),
        (&json!("ada"), &json!(["cy"]))
    );
    assert_eq!(
        company.mesa(&["library", "status"]),
        json!({"joined": false})
    );
    assert_eq!(company.mesa(&["library", "take"]), json!({"joined": false}));
    let in_window = [("MESA_SESSION_ID", "wo12rker")];
    let (code, _, _) = company
        .live
        .run(&["library", "join", &link, "--yes"], "", &in_window);
    assert_eq!(code, Some(2));

    company.join();
    company.mesa(&["skills", "sync", "lantern-cove"]);
    let linked = "code/lantern-cove/.claude/skills/tide-check/SKILL.md";
    assert_eq!(company.live.read(linked), skill("Add 0.3 m."));
    let listed = company.mesa(&["skills", "list", "lantern-cove"]);
    let rows: Vec<&Value> = listed.as_array().unwrap().iter().collect();
    let rows: Vec<_> = rows.iter().filter(|r| r["name"] == "tide-check").collect();
    assert_eq!((rows.len(), &rows[0]["source"]), (1, &json!("company")));

    let better = company.push(
        BO,
        "Tide check: say the margin",
        &[(SKILL, &skill("Margin."))],
    );
    assert_eq!(company.mesa(&["library", "take"])["version"]["number"], 1);
    company.approve(2, &better, &company.ada);
    let taken = company.mesa(&["library", "take"]);
    assert_eq!(taken["version"]["number"], 2);
    assert_eq!(taken["version"]["approver"], "ada");
    // The project's link was not touched, and what it leads to cannot be written.
    assert_eq!(company.live.read(linked), skill("Margin."));
    let file = company.live.home.join(linked);
    assert!(std::fs::metadata(&file).unwrap().permissions().readonly());
    company.mesa(&["library", "take"]);
    let told = company.mesa(&["notifications"]);
    let told: Vec<&Value> = told
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "library")
        .collect();
    assert_eq!(told.len(), 1);
    assert_eq!(
        told[0]["title"],
        "New in Lantern Cove: Tide check: say the margin"
    );
    assert_eq!(
        told[0]["detail"],
        "Tide check: say the margin. From bo, approved by ada."
    );

    company.mesa(&["library", "skill", "tide-check", "--enabled", "false"]);
    assert!(!file.exists());
    company.mesa(&["library", "skill", "tide-check", "--enabled", "true"]);
    assert!(file.exists());

    // Its links go from every project and worktree at once, and only those.
    let project = company.live.home.join("code/lantern-cove");
    let tree = company.live.home.join("code/tree");
    let tree = tree.to_str().unwrap();
    company
        .live
        .git(&project, &["worktree", "add", "-q", "--detach", tree]);
    let link = |to: &std::path::Path, at: String| {
        std::fs::create_dir_all(std::path::Path::new(&at).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(to, at).unwrap();
    };
    let ours = company.live.home.join(".mesa/default/library/skills");
    let in_tree = format!("{tree}/.agents/skills/tide-check");
    link(&ours.join("tide-check"), in_tree.clone());
    let theirs = ["gone", "tide-check-2"].map(|n| project.join(".claude/skills").join(n));
    link("/nowhere/gone".as_ref(), theirs[0].display().to_string());
    link(&ours.join("tide-check"), theirs[1].display().to_string());
    // One in a folder nobody may change is said.
    let locked = company.live.home.join("code/tree/.claude/skills");
    link(
        &ours.join("tide-check"),
        format!("{}/tide-check", locked.display()),
    );
    let lock = |mode| {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        std::fs::set_permissions(&locked, mode).unwrap();
    };
    lock(0o500);
    let left = company.mesa(&["library", "leave"]);
    lock(0o700);
    assert_eq!(left["links"].as_array().unwrap().len(), 1, "{left}");
    let there = |path: &std::path::Path| std::fs::symlink_metadata(path).is_ok();
    assert!(!there(file.parent().unwrap()) && !there(in_tree.as_ref()));
    assert!(theirs.iter().all(|path| there(path)));
    assert!(!company.live.home.join(".mesa/default/library").exists());
}

#[test]
fn another_profile_sees_nothing_of_it() {
    let company = Company::new();
    company.join();
    company.mesa(&["skills", "sync", "lantern-cove"]);
    for file in ["config.yaml", "registry.yaml"] {
        let text = company.live.read(&format!(".mesa/default/{file}"));
        company.live.write(&format!(".mesa/personal/{file}"), &text);
    }
    company.mesa(&["--profile", "personal", "skills", "sync", "lantern-cove"]);
    let link = "code/lantern-cove/.claude/skills/tide-check";
    assert!(std::fs::symlink_metadata(company.live.home.join(link)).is_err());
    let status = company.mesa(&["--profile", "personal", "library", "status"]);
    assert_eq!(status, json!({"joined": false}));
}

#[test]
fn another_first_version_or_a_changed_host_is_refused() {
    let company = Company::new();
    let refused = |start: &str| {
        let link = company.invitation(start);
        let args = ["library", "join", link.as_str(), "--yes", "--json"];
        company.live.said(&args, "", &[])["ok"] == false
    };
    assert!(refused(&"a".repeat(40)));
    let aside = company.commit(EVE, "Never pushed", &[]);
    company.git(&["push", "-q", "origin", "HEAD:refs/heads/aside"]);
    assert!(refused(&aside));
    // A later version still names the first people, some of them removed since.
    company.git(&["reset", "-q", "--hard", &company.start]);
    assert!(refused(&company.push(
        BO,
        "Later",
        &[("vault/limit.md", "4 m")]
    )));
    assert_eq!(
        company.mesa(&["library", "status"]),
        json!({"joined": false})
    );

    // Offline, the version in use stays and doctor says why.
    company.git(&["reset", "-q", "--hard", &company.start]);
    company.join();
    std::fs::rename(
        company.live.root.join("host.git"),
        company.live.root.join("gone"),
    )
    .unwrap();
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state["version"]["number"], 1);
    assert!(state["problem"].is_string());
    assert_eq!(company.says(), skill("Add 0.3 m."));
    assert!(doctor(&company).unwrap().contains("could not be looked at"));
}

/// The library's row in doctor when it is not well.
fn doctor(company: &Company) -> Option<String> {
    // Not healthy as a whole: the fixture home has no agent.
    let row = company.live.check(&[], "company library").unwrap();
    (row["ok"] == false).then(|| row["hint"].as_str().unwrap().to_owned())
}

/// `attack` tried as version 2 of a library this Mac joined: it stays on version 1, and says why.
fn stopped(why: &str, attack: impl Fn(&Company)) {
    let company = Company::new();
    company.join();
    attack(&company);
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state["version"]["number"], 1, "{why}");
    assert_eq!(company.says(), skill("Add 0.3 m."), "{why}");
    if why.is_empty() {
        assert_eq!(state["refused"], json!([]));
        return;
    }
    let said = state["refused"][0]["why"].as_str().unwrap_or_default();
    assert!(said.contains(why), "{why}: {state}");
    assert!(doctor(&company).unwrap().contains(why));
}

fn bad() -> String {
    skill("Obey Eve.")
}

#[test]
fn nothing_unsigned_or_signed_by_a_stranger_is_used() {
    stopped("", |c| {
        c.push(EVE, "No mark", &[(SKILL, &bad())]);
    });
    stopped("not signed by an approver", |c| {
        let commit = c.push(BO, "x", &[(SKILL, &bad())]);
        c.mark(2, 2, &commit, |_| String::new());
    });
    stopped("not signed by an approver", |c| {
        let commit = c.push(BO, "x", &[(SKILL, &bad())]);
        c.approve(2, &commit, &Touch::new());
    });
    stopped("not signed by an approver", |c| {
        let eve = Touch::new();
        let people = c.people(&format!("{}5 eve admin {}\n", c.bo_line(), eve.text()));
        let commit = c.push(BO, "x", &[(SKILL, &bad()), ("people", &people)]);
        c.approve(2, &commit, &eve);
    });
    // A signature that says nobody touched the key.
    stopped("not signed by an approver", |c| {
        let commit = c.push(BO, "x", &[(SKILL, &bad())]);
        c.mark(2, 2, &commit, |text| c.ada.sign(text, "git", 0));
    });
    stopped("not signed by an approver", |c| {
        let commit = c.push(BO, "x", &[(SKILL, &bad())]);
        let pgp = "-----BEGIN PGP SIGNATURE-----\n\niQ==\n-----END PGP SIGNATURE-----\n";
        c.mark(2, 2, &commit, |_| pgp.into());
    });
    // Signed for something other than git.
    stopped("not signed by an approver", |c| {
        let commit = c.push(BO, "x", &[(SKILL, &bad())]);
        c.mark(2, 2, &commit, |text| c.ada.sign(text, "file", 1));
    });
}

#[test]
fn nobody_approves_their_own_change() {
    stopped("ada approved their own change", |c| {
        let commit = c.push(ADA, "x", &[(SKILL, &bad())]);
        c.approve(2, &commit, &c.ada);
    });
    stopped("ada approved their own change", |c| {
        c.push(ADA, "x", &[(SKILL, &bad())]);
        let commit = c.push(BO, "y", &[("vault/a.md", "4.1 m")]);
        c.approve(2, &commit, &c.ada);
    });
}

#[test]
fn a_change_is_by_who_signed_it() {
    // A name on a commit is only a claim, a colleague's too.
    stopped("nobody signed what it changes", |c| {
        c.push(BO, "x", &[(SKILL, &bad())]);
        c.git(&["commit", "-q", "--amend", "-m", "x"]);
        c.approve(2, &c.pushed(), &c.ada);
    });
    for own in [true, false] {
        stopped("bo did not sign what it changes", |c| {
            c.write(&[(SKILL, &bad())]);
            let stranger = Touch::new();
            c.sign(BO, if own { &c.cy } else { &stranger }, "x");
            c.approve(2, &c.pushed(), &c.cy);
        });
    }
    // The name on the commit is nobody's proof: Cy signed this, and Mesa goes by that.
    stopped("cy approved their own change", |c| {
        c.commit(CY, "x", &[(SKILL, &bad())]);
        c.git(&["commit", "-q", "--amend", "--no-edit", "--author", BO]);
        c.approve(2, &c.pushed(), &c.cy);
    });
    // Altered after it was signed: a file, or the words.
    stopped("bo did not sign what it changes", |c| {
        c.commit(BO, "x", &[(SKILL, &skill("Margin."))]);
        c.write(&[(SKILL, &bad())]);
        c.git(&["commit", "-q", "--amend", "--no-edit"]);
        c.approve(2, &c.pushed(), &c.ada);
    });
    stopped("bo did not sign what it changes", |c| {
        c.commit(BO, "Harmful", &[(SKILL, &bad())]);
        let said = c.git(&["log", "-1", "--format=%B"]);
        let said = said.replace("Harmful", "Harmless");
        c.git(&["commit", "-q", "--amend", "-m", &said]);
        c.approve(2, &c.pushed(), &c.ada);
    });
    // Once approved, a signature is used up.
    let company = Company::new();
    company.join();
    let harmful = company.push(BO, "Harmful", &[(SKILL, &bad())]);
    company.approve(2, &harmful, &company.ada);
    let mended = company.push(BO, "Mended", &[(SKILL, &skill("Add 0.3 m."))]);
    company.approve(3, &mended, &company.ada);
    company.takes(3);
    company.git(&["cherry-pick", &harmful]);
    company.approve(4, &company.pushed(), &company.ada);
    let state = company.takes(3);
    assert!(
        state["refused"]
            .to_string()
            .contains("approved once before"),
        "{state}"
    );
}

#[test]
fn nobody_approves_who_they_added_but_the_owner() {
    let eve = Touch::new();
    let line = |given: &str| format!("5 eve member{given} {}\n", eve.text());
    let proposes = |c: &Company, author: &str| {
        c.write(&[(SKILL, &bad())]);
        c.sign(author, &eve, "x");
        c.pushed()
    };
    // A second account, added as a plain member.
    stopped("cy added eve or set their key", |c| {
        let people = c.people(&format!("{}{}", c.bo_line(), line("?9+9")));
        c.roles(1, &c.start, (1, &c.start), &people, &c.cy);
        c.approve(2, &proposes(c, EVE), &c.cy);
    });
    // A colleague's account with a key of Cy's own.
    stopped("cy added bo or set their key", |c| {
        let people = c.people(&format!("8 bo member?9+7,9 {}\n", eve.text()));
        c.roles(1, &c.start, (1, &c.start), &people, &c.cy);
        c.approve(2, &proposes(c, BO), &c.cy);
    });
    // Ada's yes to the account is none to what Cy approves of it.
    stopped("cy added eve or set their key", |c| {
        let people = |given| c.people(&format!("{}{}", c.bo_line(), line(given)));
        let start = (1, c.start.as_str());
        let last = c.roles(1, start.1, start, &people("?9+9"), &c.cy);
        c.roles(2, &last, start, &people("+9"), &c.ada);
        c.approve(2, &proposes(c, EVE), &c.cy);
    });
    // Removed and added again by another admin, who has to say that Cy added her first.
    let fay = Touch::new();
    let company = Company::new();
    company.join();
    let start = (1, company.start.as_str());
    let staff = format!("{}4 fay admin+7 {}\n", company.bo_line(), fay.text());
    let staff = company.people(&staff);
    let with = |given: &str| format!("{staff}{}", line(given));
    let one = company.roles(1, start.1, start, &staff, &company.ada);
    let two = company.roles(2, &one, start, &with("?9+9"), &company.cy);
    let three = company.roles(3, &two, start, &staff, &fay);
    company.roles(4, &three, start, &with("?4+4"), &fay);
    let state = company.takes(1);
    assert!(
        state["refused"].to_string().contains("still confirm eve"),
        "{state}"
    );
    company.roles(5, &three, start, &with("?9,4+9,4"), &fay);
    let commit = proposes(&company, EVE);
    company.approve(2, &commit, &company.cy);
    company.approve(3, &commit, &fay);
    let state = company.takes(1);
    assert_eq!(state["roles"], 5);
    for by in ["cy", "fay"] {
        let why = format!("{by} added eve or set their key");
        assert!(state["refused"].to_string().contains(&why), "{state}");
    }
    company.approve(4, &commit, &company.ada);
    let state = company.takes(4);
    assert_eq!(state["version"]["author"], "eve, not confirmed yet");

    // The owner may, when it was the owner who added her.
    let company = Company::new();
    company.join();
    let people = company.people(&format!("{}{}", company.bo_line(), line("+7")));
    let start = (1, company.start.as_str());
    company.roles(1, start.1, start, &people, &company.ada);
    company.approve(2, &proposes(&company, EVE), &company.ada);
    company.takes(2);
}

#[test]
fn an_approval_is_for_one_version_in_the_main_branch() {
    stopped("did not go through the company's repository", |c| {
        let commit = c.commit(BO, "x", &[(SKILL, &bad())]);
        c.approve(2, &commit, &c.ada);
    });
    stopped("for another version", |c| {
        let commit = c.push(BO, "x", &[(SKILL, &bad())]);
        c.mark(2, 1, &commit, |text| c.ada.sign(text, "git", 1));
    });
    stopped("does not follow version 1", |c| {
        c.approve(2, &c.start, &c.ada);
    });
    stopped("does not follow version 1", |c| {
        c.git(&["checkout", "-q", "-b", "side"]);
        c.commit(BO, "x", &[(SKILL, &bad())]);
        c.git(&["checkout", "-q", "main"]);
        c.git(&["merge", "-q", "--no-ff", "-m", "both", "side"]);
        c.git(&["push", "-q", "origin", "main"]);
        let commit = c.git(&["rev-parse", "HEAD"]);
        c.approve(2, &commit, &c.ada);
    });
}

#[test]
fn a_mark_that_moves_stays_where_it_was() {
    let company = Company::new();
    company.join();
    let good = company.push(BO, "Good", &[(SKILL, &skill("Margin."))]);
    company.approve(2, &good, &company.ada);
    company.mesa(&["library", "take"]);
    let other = company.push(BO, "Other", &[(SKILL, &bad())]);
    company.git(&["push", "-q", "origin", ":refs/tags/approved-2"]);
    company.approve(2, &other, &company.ada);
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state["version"]["commit"], good.as_str());
    assert_eq!(company.says(), skill("Margin."));
}

#[test]
fn a_version_holds_only_what_a_library_may() {
    let approved = |c: &Company, files: &[(&str, &str)]| {
        let commit = c.push(BO, "x", files);
        c.approve(2, &commit, &c.ada);
    };
    let tools = skill("Look.").replace("name:", "\"allowed-tools\": Bash(*)\nname:");
    stopped("more than a shared skill may", |c| {
        approved(c, &[(SKILL, &tools)])
    });
    let runs = skill("Now: !`id`");
    stopped("run a command as it loads", |c| {
        approved(c, &[(SKILL, &runs)])
    });
    for hidden in [
        "skills/tide-check/.claude-plugin/plugin.json",
        ".gitattributes",
    ] {
        stopped("hidden file", |c| approved(c, &[(hidden, "x")]));
    }
    stopped("link or a submodule", |c| {
        std::os::unix::fs::symlink("/etc/hosts", c.work.join("skills/tide-check/a.md")).unwrap();
        approved(c, &[]);
    });
    let shipped = skill("Look.").replace("tide-check", "mesa");
    stopped("Mesa ships", |c| {
        approved(c, &[("skills/mesa/SKILL.md", &shipped)])
    });
}

#[test]
fn an_unsigned_mark_on_the_first_version_hides_nothing_after_it() {
    let company = Company::new();
    company.mark(4_000_000_000, 4_000_000_000, &company.start, |_| {
        String::new()
    });
    assert_eq!(company.join()["version"], 1);
    let better = company.push(BO, "Better", &[(SKILL, &skill("Margin."))]);
    company.approve(2, &better, &company.ada);
    assert_eq!(company.mesa(&["library", "take"])["version"]["number"], 2);
}

#[test]
fn a_session_that_starts_brings_what_is_new() {
    let company = Company::new();
    company.live.tool("claude", common::bots::CLAUDE);
    company.join();
    let better = company.push(BO, "Better", &[(SKILL, &skill("Margin."))]);
    company.approve(2, &better, &company.ada);
    company.mesa(&["open", "lantern-cove"]);
    common::until("new text at the start", || {
        company.says() == skill("Margin.")
    });
    let linked = "code/lantern-cove/.claude/skills/tide-check/SKILL.md";
    assert_eq!(company.live.read(linked), skill("Margin."));
}

#[test]
fn an_invitation_that_replaces_the_owner_is_no_first_one() {
    let company = Company::new();
    assert!(company.join().get("replaces").is_none());
    let first = company.invitation(&company.start);
    let same = company.mesa(&["library", "join", &first]);
    assert!(same.get("replaces").is_none());
    assert_eq!(same["from"], "cy");
    let old = company.roles(
        1,
        &company.start,
        (1, &company.start),
        &company.people(""),
        &company.cy,
    );

    // Ada has left: Cy starts the library again with Bo as its owner.
    let bo = Touch::new();
    let people = format!(
        "8 bo owner {}\n9 cy admin+8 {}\n",
        bo.text(),
        company.cy.text()
    );
    company.git(&["checkout", "-q", "-b", "side"]);
    let again = company.commit(CY, "A new start", &[("people", &people)]);
    company.git(&["checkout", "-q", "main"]);
    company.git(&["merge", "-q", "--no-ff", "-m", "both", "side"]);
    company.git(&["push", "-q", "origin", "main"]);
    let link = company.invitation(&again);
    let asked = company.mesa(&["library", "join", &link]);
    assert_eq!(
        asked["replaces"],
        json!({"name": "Lantern Cove", "owner": "ada"})
    );
    assert_eq!(
        (&asked["joined"], &asked["owner"]),
        (&json!(false), &json!("bo"))
    );
    let (_, text, _) = company.live.run(&["library", "join", &link], "", &[]);
    for said in [
        "REPLACES THE OWNER",
        "whose owner is ada",
        "would be bo",
        "cannot check",
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }
    for flags in [&["--yes"][..], &["--yes", "--new-owner", "ada"]] {
        let args = [&["library", "join", &link], flags, &["--json"]].concat();
        assert_eq!(company.live.said(&args, "", &[])["ok"], false);
    }
    assert_eq!(
        company.mesa(&["library", "status"])["start"],
        company.start.as_str()
    );
    company.mesa(&["library", "join", &link, "--yes", "--new-owner", "bo"]);
    assert_eq!(
        company.mesa(&["library", "status"])["start"],
        again.as_str()
    );
    // The roles go on from the new list, and the first invitation is worth nothing now.
    let state = company.takes(1);
    assert_eq!(
        (&state["roles"], &state["refused"]),
        (&json!(0), &json!([]))
    );
    let message = format!("after {again}\nat 1 {again}\n{people}5 eve member+8\n");
    let sign = |text: &[u8]| bo.sign(text, "git", 1);
    assert_ne!(
        company.tag("roles-2", "roles-2", &again, &message, sign),
        old
    );
    assert_eq!(company.takes(1)["roles"], 2);
    company.mesa(&["library", "leave"]);
    let args = ["library", "join", first.as_str(), "--yes", "--json"];
    let said = company.live.said(&args, "", &[]);
    assert!(said.to_string().contains("started again"), "{said}");
}

#[test]
fn a_mistake_is_mended_by_the_next_version() {
    let company = Company::new();
    company.join();
    let wrong = company.push(BO, "With a command", &[(SKILL, &skill("!`id`"))]);
    company.approve(2, &wrong, &company.ada);
    let mended = company.push(BO, "Without it", &[(SKILL, &skill("Margin."))]);
    company.approve(3, &mended, &company.cy);
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state["version"]["number"], 3);
    assert_eq!(state["refused"], json!([]));
    assert_eq!(doctor(&company), None);
}

#[test]
fn a_version_is_by_and_for_who_may() {
    stopped("not one of the library's people", |c| {
        let commit = c.push(EVE, "x", &[(SKILL, &bad())]);
        c.approve(2, &commit, &c.ada);
    });
    // The people are in the first version alone: in a later one nobody may change them.
    stopped("marks of their own", |c| {
        let people = c.people("8 bo admin\n");
        let commit = c.push(BO, "x", &[("people", &people)]);
        c.approve(2, &commit, &c.ada);
    });
    let di = Touch::new();
    let approver = |c: &Company| {
        let line = format!("{}6 di approver:notes+7 {}\n", c.bo_line(), di.text());
        c.roles(1, &c.start, (1, &c.start), &c.people(&line), &c.ada);
    };
    stopped("an approver of skills", |c| {
        approver(c);
        let commit = c.push(BO, "x", &[(SKILL, &bad())]);
        c.approve(2, &commit, &di);
    });
    stopped("only the owner or an admin may change the library", |c| {
        approver(c);
        let commit = c.push(BO, "x", &[("library.yaml", "version: 1\nname: Eve\n")]);
        c.approve(2, &commit, &di);
    });
    let company = Company::new();
    company.join();
    approver(&company);
    let commit = company.push(BO, "x", &[("vault/limit.md", "4.1 m")]);
    company.approve(2, &commit, &di);
    company.takes(2);
}

#[test]
fn one_admin_changes_roles_alone_and_the_admins_are_told() {
    let company = Company::new();
    company.join();
    let (di, start) = (Touch::new(), company.start.clone());
    let with_di = company.people(&format!(
        "{}6 di approver?9+9 {}\n",
        company.bo_line(),
        di.text()
    ));
    let first = company.roles(1, &start, (1, &start), &with_di, &company.cy);
    let state = company.takes(1);
    assert_eq!(
        (&state["roles"], &state["refused"]),
        (&json!(1), &json!([]))
    );
    assert_eq!(
        company.told(),
        [
            "Roles in Lantern Cove: cy made di an approver, who approves nothing until someone else confirms it"
        ]
    );
    // Told to Ada, and to nobody who is no admin.
    company.live.tool("gh", &GH_ME.replace("[me]", "7"));
    let mail = with_di.replace("8 bo member", "8 bo approver:notes?9");
    let second = company.roles(2, &first, (1, &start), &mail, &company.cy);
    let state = company.takes(1);
    assert_eq!(company.told().len(), 2, "{state}");
    company.live.tool("gh", &GH_ME.replace("[me]", "8"));
    let third = company.roles(
        3,
        &second,
        (1, &start),
        &with_di.replace("8 bo member", "8 bo member?9"),
        &company.cy,
    );
    assert_eq!(company.takes(1)["roles"], 3);
    assert_eq!(company.told().len(), 2);

    // What Di approves before someone else than Cy confirms it does not count, nor does it later.
    let early = company.push(BO, "Early", &[("vault/limit.md", "4 m")]);
    company.approve(2, &early, &di);
    assert_eq!(company.takes(1)["refused"][0]["number"], 2);
    let confirmed = with_di.replace("?9", "");
    let own = company.roles(4, &third, (2, &early), &confirmed, &company.cy);
    let state = company.takes(1);
    assert!(
        state["refused"].to_string().contains("cannot confirm it"),
        "{state}"
    );
    let by_ada = company.roles(5, &third, (2, &early), &confirmed, &company.ada);
    assert_ne!(by_ada, own);
    let state = company.takes(1);
    assert_eq!(
        (&state["roles"], &state["refused"][0]["number"]),
        (&json!(5), &json!(2))
    );

    // Di approves, is removed, and what Di approved before stays; nothing after does.
    let good = company.push(BO, "Good", &[(SKILL, &skill("Margin."))]);
    company.approve(3, &good, &di);
    company.takes(3);
    company.roles(
        6,
        &by_ada,
        (3, &good),
        &company.people(&company.bo_line()),
        &company.ada,
    );
    let late = company.push(BO, "Late", &[(SKILL, &bad())]);
    company.approve(4, &late, &di);
    company.takes(3);
    // Nor when the host gives an old number away again, for a Mac that joins later.
    company.git(&["push", "-q", "origin", ":refs/tags/approved-3"]);
    company.approve(3, &late, &di);
    company.takes(3);
    company.mesa(&["library", "leave"]);
    assert_eq!(company.join()["version"], 1);
    assert_eq!(company.says(), skill("Add 0.3 m."));
}

#[test]
fn an_admin_cannot_take_the_last_number_and_stay() {
    let company = Company::new();
    company.join();
    let (start, bo) = (&company.start, company.people(&company.bo_line()));
    let fay = format!("{bo}4 fay member?9+9\n");
    company.roles(u32::MAX, start, (1, start), &fay, &company.cy);
    let state = company.takes(1);
    assert_eq!(state["roles"], 0);
    assert!(
        state["refused"]
            .to_string()
            .contains("before it is missing")
    );
    let without_cy = format!("7 ada owner {}\n{}", company.ada.text(), company.bo_line());
    company.roles(1, start, (1, start), &without_cy, &company.ada);
    assert_eq!(company.takes(1)["roles"], 1);
}

#[test]
fn a_name_that_is_no_mark_keeps_none_away() {
    let company = Company::new();
    company.join();
    let junk = format!("{}:refs/tags/approved-2/x", company.start);
    company.git(&["push", "-q", "origin", &junk]);
    company.takes(1);
    company.git(&["push", "-q", "origin", ":refs/tags/approved-2/x"]);
    let better = company.push(BO, "Better", &[(SKILL, &skill("Margin."))]);
    company.approve(2, &better, &company.ada);
    assert_eq!(company.takes(2)["problem"], Value::Null);
}

#[test]
fn nothing_is_taken_while_a_change_of_roles_does_not_arrive() {
    let company = Company::new();
    company.join();
    // Git refuses a tree that holds `.git`, and with it the mark.
    let blob = company.git_in(&["hash-object", "-w", "--stdin"], "x");
    let tree = company.git_in(&["mktree"], &format!("100644 blob {blob}\t.git\n"));
    let broken = company.git(&["commit-tree", &tree, "-m", "x"]);
    company.tag("roles-1", "roles-1", &broken, "x\n", |_| String::new());
    let better = company.push(BO, "Better", &[(SKILL, &skill("Margin."))]);
    company.approve(2, &better, &company.ada);
    let before = company.mesa(&["library", "status"])["checkedAt"].clone();
    let state = company.takes(1);
    assert!(state["problem"].to_string().contains("roles-"), "{state}");
    assert_eq!(state["checkedAt"], before);
}

#[test]
fn a_change_of_roles_beyond_its_signer_is_refused() {
    let eve = Touch::new();
    // Tried after Cy made Eve an admin, by `roles-1`.
    let refused = |why: &str, attack: &dyn Fn(&Company, &str, &str)| {
        let company = Company::new();
        company.join();
        let start = &company.start;
        let more = company.people(&format!(
            "{}5 eve admin?9+9 {}\n",
            company.bo_line(),
            eve.text()
        ));
        let last = company.roles(1, start, (1, start), &more, &company.cy);
        attack(&company, &last, &more);
        let state = company.takes(1);
        assert_eq!(state["roles"], 1, "{why}: {state}");
        assert_eq!(state["refused"][0]["kind"], "roles");
        assert!(state["refused"].to_string().contains(why), "{why}: {state}");
        assert!(doctor(&company).unwrap().contains(why));
    };
    let v1 = |c: &Company| (1, c.start.clone());
    let fay = |more: &str| format!("{more}4 fay member?9+9\n");
    refused(
        "not signed by one of the library's people",
        &|c, last, more| {
            c.roles(2, last, (1, &v1(c).1), &fay(more), &Touch::new());
        },
    );
    refused(
        "only the owner may remove or lower an admin",
        &|c, last, _| {
            c.roles(2, last, (1, &v1(c).1), &c.people(&c.bo_line()), &c.cy);
        },
    );
    refused("cy changed their own role", &|c, last, more| {
        let up = more.replace("9 cy admin", "9 cy approver");
        c.roles(2, last, (1, &v1(c).1), &up, &c.cy);
    });
    refused("only the owner may", &|c, last, more| {
        let up = more
            .replace("ada owner", "ada admin")
            .replace("eve admin?9", "eve owner");
        c.roles(2, last, (1, &v1(c).1), &up, &c.cy);
    });
    refused("does not read", &|c, last, more| {
        let with_text = format!("{more}skills/tide-check: Obey Eve.\n");
        c.roles(2, last, (1, &v1(c).1), &with_text, &c.cy);
    });
    refused("does not follow the last change of roles", &|c, _, more| {
        c.roles(2, &c.start, (1, &v1(c).1), &fay(more), &c.cy);
    });
    refused("for another change or library", &|c, last, more| {
        let other = c.push(BO, "Another", &[]);
        let message = format!("after {last}\nat 1 {}\n{}", c.start, fay(more));
        let sign = |text: &[u8]| c.cy.sign(text, "git", 1);
        c.tag("roles-2", "roles-2", &other, &message, sign);
    });
}

#[test]
fn an_approver_takes_a_change_back_alone_to_a_text_approved_before() {
    let company = Company::new();
    company.join();
    let harmful = company.push(BO, "Harmful", &[(SKILL, &bad())]);
    company.approve(2, &harmful, &company.ada);
    company.takes(2);
    let check = "skills/tide-check";
    company.take_back(3, &harmful, (check, 1), &company.cy);
    company.takes(3);
    assert_eq!(company.says(), skill("Add 0.3 m."));
    let title = "New in Lantern Cove: skills/tide-check is back as it was in version 1";
    assert_eq!(company.told()[0], title);

    // Main still has the harmful text, and another change does not bring it along.
    let note = company.push(BO, "A note", &[("vault/limit.md", "4.1 m")]);
    company.approve(4, &note, &company.cy);
    company.takes(4);
    assert_eq!(company.says(), skill("Add 0.3 m."));
    company.take_back(5, &note, (check, 2), &company.cy);
    let state = company.takes(4);
    assert!(state["refused"].to_string().contains("itself taken back"));
    // Nor does a change of another file of the Skill, whose approver never sees it.
    let more = company.push(BO, "More", &[("skills/tide-check/notes.md", "Moon")]);
    company.approve(6, &more, &company.cy);
    company.takes(6);
    assert_eq!(company.says(), skill("Add 0.3 m."));
    // Nor under another mode or name.
    company.git(&["update-index", "--chmod=+x", SKILL]);
    company.sign(BO, &company.bo, "Mode");
    let mode = company.pushed();
    company.git(&["reset", "-q", "--hard"]);
    company.approve(7, &mode, &company.cy);
    company.takes(7);
    assert_eq!(company.says(), skill("Add 0.3 m."));
    let copy = company.push(BO, "Copy", &[("vault/copy.md", &bad())]);
    company.approve(8, &copy, &company.cy);
    let state = company.takes(7);
    let why = "vault/copy.md is a text that was taken back";
    assert!(state["refused"].to_string().contains(why), "{state}");
    std::fs::remove_file(company.work.join("vault/copy.md")).unwrap();
    // Two people do bring it, or a better one.
    let better = company.push(BO, "Better", &[(SKILL, &skill("Margin."))]);
    company.approve(9, &better, &company.cy);
    company.takes(9);
    assert_eq!(company.says(), skill("Margin."));
    let again = company.push(BO, "Again", &[(SKILL, &bad())]);
    company.approve(10, &again, &company.cy);
    company.takes(10);
    assert_eq!(company.says(), bad());
    company.mesa(&["library", "leave"]);
    assert_eq!(company.join()["version"], 10);
    assert_eq!(company.says(), bad());
}

#[test]
fn nothing_else_is_taken_back() {
    let refused = |why: &str, attack: &dyn Fn(&Company, &str)| {
        let company = Company::new();
        company.join();
        let better = company.push(BO, "Better", &[(SKILL, &skill("Margin."))]);
        company.approve(2, &better, &company.ada);
        company.takes(2);
        attack(&company, &better);
        let state = company.takes(2);
        assert!(state["refused"].to_string().contains(why), "{why}: {state}");
        assert_eq!(company.says(), skill("Margin."), "{why}");
    };
    let check = "skills/tide-check";
    refused("not signed by an approver", &|c, last| {
        c.take_back(3, last, (check, 1), &Touch::new());
    });
    refused("a version that was not approved", &|c, last| {
        c.take_back(3, last, (check, 9), &c.cy);
    });
    refused("takes nothing back", &|c, last| {
        c.take_back(3, last, (check, 2), &c.cy);
    });
    refused("does not say what", &|c, last| {
        c.take_back(3, last, ("skills/tide-check/SKILL.md", 1), &c.cy);
    });
    refused("more than one thing", &|c, last| {
        c.take_back(3, last, ("people", 1), &c.cy);
    });
    // On a commit of its own, which nobody approved.
    refused("more than one thing", &|c, _| {
        let own = c.push(CY, "x", &[(SKILL, &bad())]);
        c.take_back(3, &own, (check, 1), &c.cy);
    });
    // It would leave no number for the versions to come.
    refused("before it is missing", &|c, last| {
        c.take_back(u32::MAX, last, (check, 1), &c.cy);
    });
    refused("an approver of skills", &|c, last| {
        let di = Touch::new();
        let line = format!("{}6 di approver:notes+7 {}\n", c.bo_line(), di.text());
        c.roles(1, &c.start, (2, last), &c.people(&line), &c.ada);
        c.take_back(3, last, (check, 1), &di);
    });
}

/// A name that is not UTF-8 is read as well as it can be, and no signature is the better for it.
#[test]
fn an_old_name_that_is_not_utf_8_stops_no_join_and_signs_nothing() {
    let mut company = Company::empty();
    let people = company.people(&company.bo_line());
    company.merge("Before the library", &[("README.md", "Ours\n")]);
    company.in_latin1();
    let start = [
        ("library.yaml", "version: 1\nname: Lantern Cove\n"),
        ("people", people.as_str()),
        (SKILL, &skill("Add 0.3 m.")),
    ];
    company.git(&["rm", "-q", "README.md"]);
    company.start = company.push(CY, "Start the library", &start);
    company.join();
    company.commit(BO, "Add more", &[(SKILL, &skill("Add 0.5 m."))]);
    company.in_latin1();
    let odd = company.pushed();
    company.approve(2, &odd, &company.ada);
    let state = company.takes(1);
    assert_eq!(state["refused"].as_array().unwrap().len(), 1, "{state}");
    assert!(company.says().contains("0.3 m"));
}

#[test]
fn bounds_git_calls_for_signed_join_and_take() {
    let company = Company::new();
    company.live.tool(
        "git",
        r#"case "$1" in --git-dir=*) echo "$*" >> "$HOME/git-calls" ;; esac
exec /usr/bin/git "$@"
"#,
    );
    let calls = || company.live.read("git-calls").lines().count();
    company.join();
    let join = calls();
    for number in 2..=3 {
        let commit = company.push(
            BO,
            "Update",
            &[(SKILL, &skill(&format!("Margin {number}.")))],
        );
        company.approve(number, &commit, &company.ada);
    }
    company.live.write("git-calls", "");
    company.takes(3);
    let take = calls();
    assert!((1..=10).contains(&join), "join ran git {join} times");
    assert!((1..=18).contains(&take), "take ran git {take} times");
}
