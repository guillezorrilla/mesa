//! The dialog of docs/spikes/prompt-answers.md as a fake pane, which does what each key did there.

use serde_json::json;

use super::*;
use crate::agents::reading::prompt_readers::asked_questions;

struct Fake {
    questions: Vec<Asked>,
    tab: usize,
    /// The cursor's row, from 0; the typed answer's field and the button come after the choices.
    at: usize,
    ticks: Vec<Vec<bool>>,
    typed: Vec<String>,
    sent: bool,
    /// Keys that reached what is behind the dialog.
    stray: usize,
    /// Close the dialog on this key, leaving a different screen behind it.
    close_on: Option<&'static str>,
    behind: &'static str,
}

impl Fake {
    fn new(questions: &[Asked]) -> Fake {
        Fake {
            ticks: questions
                .iter()
                .map(|q| vec![false; q.choices.len() + 1])
                .collect(),
            typed: vec![String::new(); questions.len()],
            questions: questions.to_vec(),
            tab: 0,
            at: 0,
            sent: false,
            stray: 0,
            close_on: None,
            behind: "──────\n❯\n──────\n  manual mode on",
        }
    }

    fn several(&self) -> bool {
        self.questions.len() > 1
    }

    fn next(&mut self) {
        self.tab += 1;
        self.at = 0;
        self.sent = !self.several();
    }

    /// What question `tab` was answered with.
    fn answer(&self, tab: usize) -> String {
        let q = &self.questions[tab];
        let labels = (0..q.choices.len())
            .filter(|n| self.ticks[tab][*n])
            .map(|n| q.choices[n]["label"].as_str().unwrap());
        let typed = self.ticks[tab][q.choices.len()].then_some(self.typed[tab].as_str());
        labels.chain(typed).collect::<Vec<_>>().join(", ")
    }

    fn choose(&mut self, n: usize) {
        let (tab, multi) = (self.tab, self.questions[self.tab].multi);
        if multi {
            self.ticks[tab][n] = !self.ticks[tab][n];
        } else {
            self.ticks[tab].fill(false);
            self.ticks[tab][n] = true;
            self.next();
        }
    }
}

impl Pane for Fake {
    fn press(&mut self, key: &str) -> Result<(), Failed> {
        if self.sent {
            self.stray += 1;
            return Ok(());
        }
        if self.close_on == Some(key) {
            self.sent = true;
            return Ok(());
        }
        if self.tab == self.questions.len() {
            match key {
                "1" => self.sent = true,
                "Left" => (self.tab, self.at) = (self.tab - 1, 0),
                _ => {}
            }
            return Ok(());
        }
        let (field, multi) = (
            self.questions[self.tab].choices.len(),
            self.questions[self.tab].multi,
        );
        let last = if multi { field + 1 } else { field };
        match key {
            "Up" => self.at = self.at.checked_sub(1).unwrap_or(last),
            "Down" => self.at = if self.at == last { 0 } else { self.at + 1 },
            "C-u" if self.at == field => {
                self.typed[self.tab].clear();
                self.ticks[self.tab][field] = false;
            }
            "Enter" if self.at == field && multi => {
                self.ticks[self.tab][field] = true;
                self.at = field + 1;
            }
            "Enter" if self.at == field => self.choose(field),
            "Enter" if self.at == field + 1 => self.next(),
            // In the field and on the button, these keys choose nothing.
            _ if self.at >= field => {}
            "Right" if self.several() => self.next(),
            "Right" => self.at = field + 1,
            "Left" => (self.tab, self.at) = (self.tab.saturating_sub(1), 0),
            digit => self.choose(digit.parse::<usize>().unwrap() - 1),
        }
        Ok(())
    }

    fn type_text(&mut self, text: &str) -> Result<(), Failed> {
        let (tab, field) = (self.tab, self.questions[self.tab].choices.len());
        assert_eq!(self.at, field, "typed outside the field");
        self.typed[tab].push_str(text);
        self.sent = self.close_on == Some("type");
        Ok(())
    }

    fn read(&mut self) -> Result<String, Failed> {
        if self.sent {
            return Ok(self.behind.into());
        }
        let mut out = "an older line\n──────\n  Ask  Boat   Gear   Submit\n\n".to_owned();
        if self.tab == self.questions.len() {
            for (tab, q) in self.questions.iter().enumerate() {
                let given = Some(self.answer(tab)).filter(|a| !a.is_empty());
                let given = given.unwrap_or("Not answered".into());
                out += &format!("  {}:  {given}\n", q.header);
            }
            out += "\n  ❯ 1. Submit answers\n    2. Cancel\n\n  ←/→ to switch · enter to select · esc to cancel\n";
            return Ok(out);
        }
        let q = &self.questions[self.tab];
        let (field, ticks) = (q.choices.len(), &self.ticks[self.tab]);
        // Wrapped, as in a narrow pane.
        out += &format!("  │ {}\n", q.text.replacen(' ', "\n  │ ", 1));
        let typed = match self.typed[self.tab].as_str() {
            "" => "Type something else",
            typed => typed,
        };
        let labels = q.choices.iter().map(|c| c["label"].as_str().unwrap());
        for (n, label) in labels.chain([typed]).enumerate() {
            let cursor = if n == self.at { "❯" } else { " " };
            let (before, after) = match (q.multi, ticks[n]) {
                (true, true) => ("[✔] ", ""),
                (true, false) => ("[ ] ", ""),
                (false, true) => ("", " ✔"),
                (false, false) => ("", ""),
            };
            out += &format!("  {cursor} {}. {before}{label}{after}\n", n + 1);
        }
        if q.multi {
            let cursor = if self.at == field + 1 { "❯" } else { " " };
            out += &format!(
                "  {cursor}    {}\n",
                if self.several() { "Next" } else { "Submit" }
            );
        }
        out += match (self.at < field, self.several()) {
            (true, true) => "\n  ←/→ to switch · esc to cancel\n",
            (true, false) => "\n  space to toggle · esc to cancel\n",
            _ => "\n  enter to confirm · esc to cancel\n",
        };
        Ok(out)
    }

    fn pause(&mut self) {}
}

fn questions(several: bool) -> Vec<Asked> {
    let gear = json!({"header": "Gear", "question": "What goes on board?", "multiSelect": true,
        "options": [{"label": "Nets"}, {"label": "Lamps"}, {"label": "Charts"}]});
    let boat = json!({"header": "Boat", "question": "Which boat goes first?",
        "options": [{"label": "Skiff"}, {"label": "Trawler"}]});
    let harbor = json!({"header": "Harbor", "question": "Where does it land?",
        "options": [{"label": "North pier"}, {"label": "South beach"}]});
    let all = if several {
        json!([boat, gear, harbor])
    } else {
        json!([gear])
    };
    asked_questions(Some(&json!({"questions": all}))).unwrap()
}

fn reply(options: &[usize], text: Option<&str>) -> Reply {
    Reply {
        options: options.to_vec(),
        text: text.map(str::to_owned),
    }
}

#[test]
fn every_question_is_answered_and_the_dialog_sent_once() {
    let asked = questions(true);
    let mut pane = Fake::new(&asked);
    let replies = [
        (0, reply(&[1], None)),
        (1, reply(&[0, 2], Some("a bell"))),
        (2, reply(&[], Some("the old jetty"))),
    ];
    assert!(give(&mut pane, &asked, &replies).unwrap().is_empty());
    assert!(pane.sent);
    assert_eq!(pane.stray, 0);
    let given: Vec<String> = (0..3).map(|at| pane.answer(at)).collect();
    assert_eq!(given, ["Trawler", "Nets, Charts, a bell", "the old jetty"]);
}

#[test]
fn one_answer_waits_for_the_others_and_a_second_one_replaces_it() {
    let asked = questions(true);
    let mut pane = Fake::new(&asked);
    let first = [(1, reply(&[0, 1], Some("a bell")))];
    assert_eq!(give(&mut pane, &asked, &first).unwrap(), [0, 2]);
    assert!(!pane.sent);
    let again = [(1, reply(&[2], None))];
    assert_eq!(give(&mut pane, &asked, &again).unwrap(), [0, 2]);
    assert_eq!(pane.answer(1), "Charts");
    assert_eq!(
        give(&mut pane, &asked, &[(0, reply(&[0], None))]).unwrap(),
        [2]
    );
    assert!(
        give(&mut pane, &asked, &[(2, reply(&[1], None))])
            .unwrap()
            .is_empty()
    );
    assert!(pane.sent);
    assert_eq!(pane.stray, 0);
}

#[test]
fn one_question_of_several_choices_is_sent_by_its_button() {
    let asked = questions(false);
    for (given, said) in [
        (reply(&[0, 1], None), "Nets, Lamps"),
        (reply(&[], Some("rope")), "rope"),
    ] {
        let mut pane = Fake::new(&asked);
        assert_eq!(
            showing(&pane.read().unwrap(), &asked),
            Some(Step::Question(0))
        );
        assert!(give(&mut pane, &asked, &[(0, given)]).unwrap().is_empty());
        assert!(pane.sent);
        assert_eq!((pane.stray, pane.answer(0).as_str()), (0, said));
    }
}

#[test]
fn a_dialog_that_went_away_gets_no_key() {
    let asked = questions(true);
    let mut pane = Fake::new(&asked);
    pane.sent = true;
    assert!(give(&mut pane, &asked, &[(0, reply(&[0], None))]).is_err());
    assert_eq!(pane.stray, 0);
}

#[test]
fn losing_the_question_mid_answer_stops_before_the_next_key() {
    let asked = questions(false);
    for (key, behind, answer) in [
        ("Down", "❯ composer", reply(&[], Some("rope"))),
        ("type", "❯ composer", reply(&[], Some("rope"))),
        (
            "1",
            "1. [✔] Nets\n2. [ ] Lamps\nspace to toggle · esc to cancel",
            reply(&[0, 1], None),
        ),
        (
            "Right",
            "❯ Submit\nenter to confirm · esc to cancel",
            reply(&[0], None),
        ),
    ] {
        let mut pane = Fake::new(&asked);
        pane.close_on = Some(key);
        pane.behind = behind;
        assert!(give(&mut pane, &asked, &[(0, answer)]).is_err(), "{key}");
        assert!(pane.sent, "{key}");
        assert_eq!(pane.stray, 0, "{key}");
    }
}

#[test]
fn an_ambiguous_or_truncated_summary_is_never_sent() {
    let mut asked = questions(true);
    asked[1].header = asked[0].header.clone();
    let mut pane = Fake::new(&asked);
    let replies = [(0, reply(&[0], None)), (2, reply(&[0], None))];
    assert!(give(&mut pane, &asked, &replies).is_err());
    assert!(!pane.sent);

    let asked = questions(true);
    let mut pane = Fake::new(&asked);
    pane.questions[1].header = "Missing".into();
    assert!(give(&mut pane, &asked, &replies).is_err());
    assert!(!pane.sent);
}
