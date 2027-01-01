//! The app cases of where a bot is: `mesa bots pins`.

use crate::common;

use common::Live;
use common::bots::{done, inside, refused, scout};
use serde_json::{Value, json};

const FILE: &str = ".mesa/default/bots.yaml";

fn names(live: &Live) -> Vec<Value> {
    let bots = done(live, &["list"]);
    bots.as_array()
        .unwrap()
        .iter()
        .map(|b| b["name"].clone())
        .collect()
}

#[test]
fn pinned_bots_come_first_in_their_order_until_unpinned() {
    let live = Live::new();
    for name in ["scout", "tide", "lark"] {
        done(&live, &["create", name]);
    }
    assert_eq!(done(&live, &["pins"]), json!({"pinned": []}));
    assert_eq!(names(&live), ["scout", "tide", "lark"]);

    let pinned = done(&live, &["pins", "lark", "TIDE", "lark"]);
    assert_eq!(pinned, json!({"pinned": ["lark", "tide"]}));
    assert_eq!(names(&live), ["lark", "tide", "scout"]);
    assert_eq!(done(&live, &["list"])[1]["pin"], 2);

    done(&live, &["set", "lark", "name", "wren"]);
    assert_eq!(done(&live, &["pins"]), json!({"pinned": ["wren", "tide"]}));
    assert_eq!(done(&live, &["pins", "--none"]), json!({"pinned": []}));
    assert_eq!(names(&live), ["scout", "tide", "wren"]);
    assert!(!live.read(FILE).contains("pin:"));
}

#[test]
fn only_the_person_pins_and_only_a_bot_there_is() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    let (_, said) = refused(&live, &["bots", "pins", "scout"], &inside("home0001"));
    assert!(said.contains("the person's"), "{said}");
    assert_eq!(
        refused(&live, &["bots", "pins", "scout", "gull"], &[]).0,
        "not_found"
    );
    assert_eq!(
        refused(&live, &["bots", "pins", "scout", "--none"], &[]).0,
        "usage"
    );
    assert_eq!(done(&live, &["pins"]), json!({"pinned": []}));
}
