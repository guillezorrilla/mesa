//! The workers a `mesa worker` call in a transcript started, read from what it printed (its
//! receipt): the chat keys a start card on these ids and looks the rest up live, since a shorter
//! receipt (#1448) may drop every other field. A script tool's step may print only a dispatch
//! receipt, its output arriving in a later step of the turn (#1455): `by_step` reads it there.

/// Whether `target`, a tool call's command, runs `mesa worker` (not `mesa workers`).
pub fn runs_worker(target: &str) -> bool {
    target.match_indices("mesa worker").any(|(at, word)| {
        target[at + word.len()..]
            .chars()
            .next()
            .is_none_or(|c| !id_char(c))
    })
}

const fn id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// The id that starts `rest`, if any.
fn id_at(rest: &str) -> Option<&str> {
    let end = rest.find(|c| !id_char(c)).unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

/// A session id alone on the first line, as `mesa worker` prints one: eight lowercase letters and digits.
fn bare_id(line: &str) -> Option<&str> {
    let line = line.trim().trim_matches(['"', '\'']);
    crate::profile::context::is_session_id(line).then_some(line)
}

/// The ids of the workers `output` says a `mesa worker` call (`target`) started, in order, each
/// once; none for another command. It reads the JSON receipt (`"worker":"<id>"` or the record's
/// `"data":{"id":"<id>"`) and the text (`worker <id>` or `<task> running in <id>` on a line, or
/// the id alone on the first line).
pub fn started(target: &str, output: &str) -> Vec<String> {
    if !runs_worker(target) {
        return Vec::new();
    }
    let mut ids = receipts(output);
    // The text form prints the id first; any later line is something else's.
    if let Some(id) = output
        .lines()
        .find(|l| !l.trim().is_empty())
        .and_then(bare_id)
        .filter(|id| !ids.iter().any(|seen| seen == id))
    {
        ids.push(id.to_owned());
    }
    ids
}

/// The worker ids each step of one turn started: a `mesa worker` step's own, or, when it printed
/// none (a script tool's dispatch receipt), the receipts in the first later step that has any and
/// runs no other mesa command (a poll's result), before the next `mesa worker` step. `steps` are each tool step's command, output and status.
pub fn by_step(steps: &[Option<(&str, &str, &str)>]) -> Vec<Vec<String>> {
    let mut found = vec![Vec::new(); steps.len()];
    let mut waiting = None;
    for (at, &step) in steps.iter().enumerate() {
        let Some((target, output, status)) = step else {
            continue;
        };
        if runs_worker(target) {
            found[at] = started(target, output);
            waiting = (status != "failed" && found[at].is_empty()).then_some(at);
        } else if let Some(start) = waiting.filter(|_| !target.contains("mesa ")) {
            found[start] = receipts(output);
            if !found[start].is_empty() {
                waiting = None;
            }
        }
    }
    found
}

/// The worker ids a start's receipt names in `output`, JSON or text, in order, each once: only
/// session ids, so a task's `t-` id printed beside it is none.
fn receipts(output: &str) -> Vec<String> {
    let compact: String = output.split_whitespace().collect::<Vec<_>>().join("");
    let mut ids: Vec<String> = Vec::new();
    let mut add = |id: &str| {
        if crate::profile::context::is_session_id(id) && !ids.iter().any(|seen| seen == id) {
            ids.push(id.to_owned());
        }
    };
    for marker in [
        "\"worker\":\"",
        "\"worker\":{\"id\":\"",
        "\"data\":{\"id\":\"",
    ] {
        for (at, _) in compact.match_indices(marker) {
            if let Some(id) = id_at(&compact[at + marker.len()..]) {
                add(id);
            }
        }
    }
    for (at, word) in output.match_indices(" running in ") {
        if let Some(id) = id_at(&output[at + word.len()..]) {
            add(id);
        }
    }
    for line in output.lines() {
        if let Some(id) = line.trim_start().strip_prefix("worker ").and_then(id_at) {
            add(id);
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::{by_step, started};

    #[test]
    fn reads_each_receipt_form() {
        let task_json = r#"{"ok":true,"data":{"task":{"id":"t-a1","worker":"ab12cd34"},"worker":{"id":"ab12cd34","agent":"claude"}}}"#;
        assert_eq!(
            started("mesa worker lantern-cove --task t-a1 --json", task_json),
            ["ab12cd34"]
        );
        let open_json = r#"{"ok":true,"data":{"id":"ef56gh78","agent":"claude"}}"#;
        assert_eq!(
            started("mesa worker lantern-cove 'Sort berths' --json", open_json),
            ["ef56gh78"]
        );
        assert_eq!(
            started(
                "mesa worker lantern-cove --task t-b2",
                "t-b2 running in zz99yy88\n"
            ),
            ["zz99yy88"]
        );
        assert_eq!(
            started(
                "mesa worker lantern-cove 'Sort'",
                "qq11ww22\nwarning: slow\n"
            ),
            ["qq11ww22"]
        );
        let short = r#"{"ok":true,"data":{"worker":"kk33ll44","next":"mesa tasks"}}"#;
        assert_eq!(
            started("cd x && mesa worker tide-pool --json", short),
            ["kk33ll44"]
        );
    }

    #[test]
    fn reads_the_short_text_receipt() {
        let text = "worker kk33ll44  task t-a1  branch session/calm-cove  state working\nnext: end your turn";
        assert_eq!(
            started("mesa worker tide-pool --task t-a1", text),
            ["kk33ll44"]
        );
    }

    #[test]
    fn a_task_id_beside_a_start_is_no_worker() {
        let both = r#"{"ok":true,"data":{"id":"t-mm55nn66","graph":"tides"}}
{"ok":true,"data":{"worker":"pp77qq88","task":"t-mm55nn66"}}"#;
        let script = "await $`mesa tasks create x --json`; await $`mesa worker tide-pool --task t-mm55nn66 --json`";
        assert_eq!(started(script, both), ["pp77qq88"]);
    }

    #[test]
    fn a_script_receipt_in_a_later_step_belongs_to_the_start() {
        let script = "await Promise.all([$`mesa worker tide-pool 'a' --json`, $`mesa worker tide-pool 'b' --json`])";
        let later = r#"<result>[{"ok":true,"data":{"worker":"aa11bb22"}},{"ok":true,"data":{"worker":"cc33dd44"}}]</result>"#;
        let tasks = r#"{"ok":true,"data":{"tasks":[{"id":"t-x","worker":"ee55ff66"}]}}"#;
        let steps = [
            Some((script, "(dispatched #4)", "done")),
            None,
            Some(("Poll", later, "done")),
            Some(("mesa tasks --json", tasks, "done")),
        ];
        let found = by_step(&steps);
        assert_eq!(found[0], ["aa11bb22", "cc33dd44"]);
        assert!(found[1..].iter().all(Vec::is_empty));
        let failed = Some((script, "no project", "failed"));
        let unrelated = Some(("Read", "worker aa11bb22", "done"));
        assert!(
            by_step(&[steps[0], failed, unrelated])
                .iter()
                .all(Vec::is_empty)
        );
    }

    #[test]
    fn other_commands_start_none() {
        assert!(started("mesa workers --json", "ab12cd34").is_empty());
        assert!(started("ls", "ab12cd34").is_empty());
        assert!(started("mesa worker tide-pool 'x'", "error: no project tide-pool").is_empty());
        // A word that looks like an id, past the first line, is not one.
        assert!(started("mesa worker tide-pool 'x'", "started\ncomplete\n").is_empty());
    }
}
