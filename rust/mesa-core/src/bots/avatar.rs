//! A bot's avatar: one of twelve animals on a tile of one of eight colours, as `<animal>-<colour>`.
//! The app draws them (apps/desktop/src/features/bots/avatar/animalArt.ts).

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

const ANIMALS: &[&str] = &[
    "cat", "owl", "fox", "rabbit", "koala", "frog", "penguin", "dog", "bear", "panda", "tiger",
    "pig",
];
const COLORS: &[&str] = &[
    "blue", "orange", "green", "pink", "purple", "yellow", "teal", "red",
];

/// FNV-1a, so a name gives the same avatar on every machine and in every version.
fn hash(name: &str) -> usize {
    name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    }) as usize
}

fn parts(avatar: &str) -> Option<(&str, &str)> {
    avatar
        .split_once('-')
        .filter(|(animal, color)| ANIMALS.contains(animal) && COLORS.contains(color))
}

/// The avatar of `name`, the same each time while `taken` is: its own, else the next animal no
/// other bot has, and once every animal is taken the next pair that is free.
pub(crate) fn pick(name: &str, taken: &[&str]) -> String {
    let hash = hash(name);
    let color = hash / ANIMALS.len();
    let at = |step: usize| {
        let animal = ANIMALS[(hash + step) % ANIMALS.len()];
        let color = COLORS[(color + step / ANIMALS.len()) % COLORS.len()];
        (animal, format!("{animal}-{color}"))
    };
    let used = |animal: &str| {
        taken
            .iter()
            .any(|t| parts(t).is_some_and(|p| p.0 == animal))
    };
    let free_animal = (0..ANIMALS.len()).map(at).find(|(animal, _)| !used(animal));
    let free_pair = || {
        (0..ANIMALS.len() * COLORS.len())
            .map(at)
            .find(|(_, pair)| !taken.contains(&pair.as_str()))
    };
    free_animal.or_else(free_pair).unwrap_or_else(|| at(0)).1
}

/// The avatar `bot` shows: its own, or its name's when it has none this version knows.
pub(crate) fn of(bot: &Value) -> String {
    match bot["avatar"].as_str().filter(|a| parts(a).is_some()) {
        Some(avatar) => avatar.to_owned(),
        None => pick(bot["name"].as_str().unwrap_or_default(), &[]),
    }
}

/// The avatars of `bots`.
pub(crate) fn taken(bots: &[Value]) -> Vec<String> {
    bots.iter().map(of).collect()
}

/// `text` as an avatar of `bot`: an id, or an animal alone on the colour it has now.
pub(crate) fn checked(bot: &Value, text: &str) -> Result<String, Failure> {
    let now = of(bot);
    let color = parts(&now).map_or(COLORS[0], |(_, color)| color);
    let id = if ANIMALS.contains(&text) {
        format!("{text}-{color}")
    } else {
        text.to_owned()
    };
    if parts(&id).is_some() {
        return Ok(id);
    }
    let message = format!(
        "no avatar {text}: it is an animal ({}), alone or with a colour ({}), such as fox-blue",
        ANIMALS.join(", "),
        COLORS.join(", ")
    );
    Err(Failure::new("usage", message))
}

/// `mesa bots avatars`: every id, and with `--for` the one a new bot of that name gets.
pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    let ids: Vec<String> = ANIMALS
        .iter()
        .flat_map(|animal| COLORS.iter().map(move |color| format!("{animal}-{color}")))
        .collect();
    let mut data = json!({"animals": ANIMALS, "colors": COLORS, "ids": ids});
    let mut text = format!(
        "animals: {}\ncolours: {}\nan avatar is both, such as fox-blue",
        ANIMALS.join(", "),
        COLORS.join(", ")
    );
    if let Some(name) = call.values.value("for") {
        let taken = taken(&store::list(call)?);
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        let pick = pick(name, &taken);
        text.push_str(&format!("\n{name} gets {pick}"));
        data["pick"] = json!(pick);
    }
    Ok(say_data(call.json, &data, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_one_avatar_and_no_two_bots_share_one_while_some_are_free() {
        assert_eq!(pick("scout", &[]), pick("scout", &[]));
        let mut taken: Vec<String> = Vec::new();
        for n in 0..ANIMALS.len() * COLORS.len() {
            let have: Vec<&str> = taken.iter().map(String::as_str).collect();
            let next = pick("scout", &have);
            assert!(!taken.contains(&next), "{next}");
            let animal = next.split('-').next().unwrap();
            if n < ANIMALS.len() {
                assert!(!taken.iter().any(|t| t.starts_with(animal)), "{next}");
            }
            taken.push(next);
        }
        let all: Vec<&str> = taken.iter().map(String::as_str).collect();
        assert_eq!(pick("scout", &all), pick("scout", &[]));
    }

    #[test]
    fn an_unknown_avatar_is_the_names() {
        let own = pick("scout", &[]);
        for avatar in [json!(null), json!("dragon-blue"), json!("fox"), json!("")] {
            assert_eq!(of(&json!({"name": "scout", "avatar": avatar})), own);
        }
        let bot = json!({"name": "scout", "avatar": "fox-teal"});
        assert_eq!(of(&bot), "fox-teal");
        assert_eq!(checked(&bot, "pig").unwrap(), "pig-teal");
        assert_eq!(checked(&bot, "pig-red").unwrap(), "pig-red");
        assert!(checked(&bot, "dragon").is_err());
    }
}
