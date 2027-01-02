//! A rule in words, as the CLI, the phone and the library say it.

use serde_json::Value;

/// automations/describe.ts `describeAutomation` as `automationsList` prints a rule.
pub(crate) fn listed(rule: &Value) -> String {
    let s = |k: &str| rule[k].as_str().unwrap_or_default();
    let when = when_words(rule);
    let action = match s("run") {
        "skill" => format!("run skill {}", s("skill")),
        "send" => format!("message session {}", s("session")),
        "open" => "open a session".to_owned(),
        "ask" => match rule.get("monitor") {
            Some(monitor) => format!(
                "ask {} to check {}",
                s("bot"),
                crate::automations::monitor::names(monitor)
            ),
            None => format!("ask {}", s("bot")),
        },
        _ => "refresh sources".to_owned(),
    };
    let agent = Some(s("agent"))
        .filter(|a| !a.is_empty())
        .map(|a| format!(" with {}", crate::agents::command::label(a)))
        .unwrap_or_default();
    let guardrail = if s("guardrail") == "ask" {
        "asks first"
    } else {
        "runs without asking"
    };
    let enabled = if rule["enabled"] == true {
        "enabled"
    } else {
        "disabled"
    };
    format!(
        "{} ({}, {enabled}): {when}, {action}{agent}, {guardrail}",
        s("name"),
        s("project")
    )
}

/// When `rule` fires, in words.
pub(crate) fn when_words(rule: &Value) -> String {
    let s = |k: &str| rule[k].as_str().unwrap_or_default();
    match s("when") {
        "cron" => cron_words(s("cron")),
        "file" => format!("When {} changes", s("file")),
        "asked" => format!("When someone asks {}", s("bot")),
        "once" => "Once".to_owned(),
        "pr" => pr_words(s("pr"), s("project")) + &limit_words(rule) + &again_words(s("again")),
        "ticket" if rule.get("changes").is_some() => {
            format!("{} if tickets changed", cron_words(s("changes")))
        }
        "ticket" if rule.get("savedView").is_some() => {
            format!("When a new ticket appears in {}", s("savedView"))
        }
        "ticket" => ticket_words(rule["view"].as_str(), s("project")),
        _ => format!("When a session becomes {}", s("state")),
    }
}

/// describe.ts `prWords`: a pull request event in `project`, in words.
fn pr_words(event: &str, project: &str) -> String {
    match event {
        "opened" => format!("When a pull request opens in {project}"),
        "check-failed" => format!("When a check fails on a pull request in {project}"),
        "checks-passed" => format!("When the checks of a pull request in {project} pass"),
        "review-asked" => format!("When a pull request in {project} asks for your review"),
        "review" => format!("When a pull request in {project} gets a review"),
        "conflicted" => format!("When a pull request in {project} gets conflicts"),
        "merged" => format!("When a pull request merges in {project}"),
        "released" => format!("When {project} has a new release or tag"),
        _ => format!("When a pull request in {project} gets a comment"),
    }
}

/// describe.ts `limitWords`: the pull requests a rule is limited to, in words.
fn limit_words(rule: &Value) -> String {
    let limits = [("author", "by"), ("label", "labelled"), ("into", "into")];
    let limits = limits.iter().filter_map(|(key, word)| {
        let limit = rule[key].as_str()?;
        Some(format!("{word} {limit}"))
    });
    match limits.collect::<Vec<_>>().join(", ") {
        none if none.is_empty() => none,
        limits => format!(" ({limits})"),
    }
}

/// describe.ts `againWords`: the later looks of a rule, `2,8,24`, in words.
fn again_words(hours: &str) -> String {
    match hours.rsplit_once(',') {
        _ if hours.is_empty() => String::new(),
        Some((first, last)) => {
            let first = first.replace(',', ", ");
            format!(", and again {first} and {last} hours later")
        }
        None if hours == "1" => ", and again 1 hour later".to_owned(),
        None => format!(", and again {hours} hours later"),
    }
}

/// describe.ts `ticketWords`: a new ticket in `project`'s views, in words.
fn ticket_words(view: Option<&str>, project: &str) -> String {
    match view {
        Some(view) => format!("When a new ticket appears in {project}'s {view} view"),
        None => format!("When a new ticket appears in {project}'s followed views"),
    }
}

/// describe.ts `dayTime`: a time of the day as the app says every other one, 9:00 AM.
fn day_time(hour: &str, minute: &str) -> String {
    let hour = hour.parse::<u64>().unwrap_or(0);
    let half = if hour % 24 < 12 { "AM" } else { "PM" };
    let of_twelve = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    format!("{of_twelve}:{minute:0>2} {half}")
}

/// describe.ts `cronWords`: a cron schedule's common shapes in words, else its expression.
fn cron_words(expression: &str) -> String {
    let parts: Vec<&str> = crate::shared::formats::schema::js_trim(expression)
        .split_whitespace()
        .collect();
    let at = |i: usize| parts.get(i).copied();
    let (minute, hour, weekday) = (
        at(0).unwrap_or(""),
        at(1).unwrap_or(""),
        at(4).unwrap_or(""),
    );
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if parts.get(2..) == Some(&["1", "*", "*"][..]) && number(hour) && number(minute) {
        return format!("On the first of every month at {}", day_time(hour, minute));
    }
    if at(2) == Some("*") && at(3) == Some("*") {
        if matches!(weekday, "1-5" | "0,6") && (hour == "*" || hour.starts_with("*/")) {
            let interval = cron_words(&format!("{minute} {hour} * * *"));
            if !interval.starts_with("On cron") {
                let days = if weekday == "1-5" {
                    "weekdays"
                } else {
                    "weekends"
                };
                return format!("{interval} on {days}");
            }
        }
        if hour == "*" && weekday == "*" {
            if minute == "*" {
                return "Every minute".into();
            }
            if let Some(n) = minute.strip_prefix("*/").filter(|n| number(n)) {
                return format!("Every {n} minutes");
            }
            if number(minute) {
                return format!("Every hour at :{minute:0>2}");
            }
        }
        if minute == "0"
            && weekday == "*"
            && let Some(n) = hour.strip_prefix("*/").filter(|n| number(n))
        {
            return format!("Every {n} hours");
        }
        const DAYS: [&str; 7] = [
            "Sundays",
            "Mondays",
            "Tuesdays",
            "Wednesdays",
            "Thursdays",
            "Fridays",
            "Saturdays",
        ];
        let days = match weekday {
            "*" => Some("Every day"),
            "1-5" => Some("Weekdays"),
            "0,6" => Some("Weekends"),
            w if number(w) => Some(DAYS[(w.parse::<f64>().unwrap_or(0.0) % 7.0) as usize]),
            _ => None,
        };
        if let Some(days) = days
            && number(minute)
            && number(hour)
        {
            return format!("{days} at {}", day_time(hour, minute));
        }
    }
    format!("On cron {expression}")
}

#[cfg(test)]
mod tests {
    use super::cron_words;

    #[test]
    fn cron_words_reads_the_common_shapes() {
        assert_eq!(cron_words("* * * * *"), "Every minute");
        assert_eq!(cron_words("*/5 * * * *"), "Every 5 minutes");
        assert_eq!(cron_words("7 * * * *"), "Every hour at :07");
        assert_eq!(cron_words("0 */6 * * *"), "Every 6 hours");
        assert_eq!(cron_words("30 9 * * 1-5"), "Weekdays at 9:30 AM");
        assert_eq!(cron_words("0 8 * * 7"), "Sundays at 8:00 AM");
        assert_eq!(
            cron_words("0 9 1 * *"),
            "On the first of every month at 9:00 AM"
        );
        assert_eq!(cron_words("5 0 * * *"), "Every day at 12:05 AM");
        assert_eq!(cron_words("30 12 * * *"), "Every day at 12:30 PM");
        assert_eq!(cron_words("0 8 1 2 *"), "On cron 0 8 1 2 *");
    }
}
