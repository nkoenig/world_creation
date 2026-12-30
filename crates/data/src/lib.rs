//! Loads and checks the JSON files in `data/`. They are built into the program, so nothing can go missing.

use serde::de::DeserializeOwned;
use sim::{
    Reason, Rules,
    rules::{Change, Effect, Family},
    wishes::LONGEST_REST,
};

/// Texts that the game shows by name.
const NEWS: [&str; 15] = [
    "wish.granted",
    "wish.gone",
    "wish.made",
    "news.spoiled",
    "news.unspoiled",
    "news.founded",
    "news.moved",
    "news.gone",
    "news.started_again",
    "news.invented",
    "news.not_swayed",
    "news.saving",
    "news.backup",
    "news.damaged",
    "why.whisper",
];

/// The rules, or a list of everything that is wrong with the files.
pub fn load() -> Result<Rules, Vec<String>> {
    let rules = Rules {
        balance: read("balance.json", include_str!("../../../data/balance.json"))?,
        powers: read("powers.json", include_str!("../../../data/powers.json"))?,
        wishes: read("wishes.json", include_str!("../../../data/wishes.json"))?,
        names: read("names.json", include_str!("../../../data/names.json"))?,
        text: read("text.json", include_str!("../../../data/text.json"))?,
    };
    let problems = check(&rules);
    if problems.is_empty() { Ok(rules) } else { Err(problems) }
}

fn read<T: DeserializeOwned>(file: &str, json: &str) -> Result<T, Vec<String>> {
    serde_json::from_str(json).map_err(|problem| vec![format!("{file}: {problem}")])
}

/// Mistakes that JSON alone cannot catch.
pub fn check(rules: &Rules) -> Vec<String> {
    let mut problems = Vec::new();
    let mut need = |ok: bool, problem: String| {
        if !ok {
            problems.push(problem);
        }
    };
    let words = |text: &str| text.split_whitespace().count();
    let balance = &rules.balance;
    need(balance.grit.spoiled < balance.grit.recovered, "balance: spoiled must be below recovered".into());
    need(balance.grit.recovered <= balance.grit.hardy, "balance: recovered must not be above hardy".into());
    need(balance.valley.max_villages > 0 && balance.valley.spacing > 0, "balance: the valley needs room for a village".into());
    need(balance.belief.start <= balance.belief.tank, "balance: starting belief does not fit in the tank".into());
    need(!rules.names.first.is_empty() && !rules.names.last.is_empty(), "names: both lists need at least one name".into());

    let known = |invention: &String| balance.ideas.inventions.contains(invention);
    for (id, power) in &rules.powers {
        need((0.0..=1.0).contains(&power.cost_share) && power.cost_share > 0.0, format!("power {id}: cost_share must be above 0, up to 1"));
        need(!power.effects.is_empty(), format!("power {id}: needs an effect"));
        need(!power.good_text.is_empty(), format!("power {id}: needs a good side"));
        // Pillar 1: every power has a price that the player can see.
        need(!power.risky_text.is_empty(), format!("power {id}: needs a risky side"));
        let suggests = power.effects.contains(&Effect::Suggest);
        need(suggests || !power.flip_side.is_empty(), format!("power {id}: needs a flip side"));
        need(!(power.family == Family::Disaster && power.counts_as_gift), format!("power {id}: a disaster is not a gift"));
        for flip in &power.flip_side {
            need((0.0..=1.0).contains(&flip.chance), format!("power {id}: a chance goes from 0 to 1"));
            need(flip.delay_years >= 0.0, format!("power {id}: a delay cannot be negative"));
        }
        for effect in power.effects.iter().chain(power.flip_side.iter().map(|f| &f.effect)) {
            match effect {
                Effect::Village { field, .. } => {
                    need(!field.is_worked_out(), format!("power {id}: {field:?} is worked out and cannot be changed"))
                }
                Effect::Teach { invention } => need(known(invention), format!("power {id}: unknown invention {invention}")),
                Effect::Moisture { years, .. } | Effect::Fertility { years, .. } => {
                    need(*years > 0.0, format!("power {id}: years must be above 0"))
                }
                _ => {}
            }
        }
    }
    for (id, wish) in &rules.wishes {
        need(!wish.when.is_empty(), format!("wish {id}: needs a cause"));
        need(words(&wish.text) <= 15, format!("wish {id}: more than 15 words"));
        need(!wish.eased.is_empty(), format!("wish {id}: needs a text for when it passes by itself"));
        // The first village never moves.
        need(wish.otherwise.iter().any(|o| !o.moves), format!("wish {id}: needs something that can go wrong at home"));
        need(wish.otherwise.iter().all(|o| o.weight > 0.0), format!("wish {id}: weights must be above 0"));
        need((0.0..=LONGEST_REST).contains(&wish.rest_years), format!("wish {id}: rest_years goes from 0 to {LONGEST_REST}"));
        for power in &wish.suggests {
            need(rules.powers.contains_key(power), format!("wish {id}: unknown power {power}"));
        }
        for condition in wish.when.iter().chain([&wish.granted_if]) {
            need(condition.above.is_some() != condition.below.is_some(), format!("wish {id}: use either above or below"));
        }
        let changes = wish.if_granted.iter().chain(&wish.alone.changes).chain(wish.otherwise.iter().flat_map(|o| &o.changes));
        for Change { field, .. } in changes {
            need(!field.is_worked_out(), format!("wish {id}: {field:?} is worked out and cannot be changed"));
        }
    }
    for key in Reason::ALL.iter().map(|r| r.key()).chain(NEWS) {
        need(rules.text.contains_key(key), format!("text: {key} is missing"));
    }
    for (id, _) in rules.powers.iter().filter(|(_, p)| !p.flip_side.is_empty()) {
        need(rules.text.contains_key(&format!("flip.{id}")), format!("text: flip.{id} is missing"));
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_good() {
        assert_eq!(load().err(), None);
    }

    #[test]
    fn mistakes_are_named() {
        let mut rules = load().unwrap();
        rules.wishes.get_mut("river_dried").unwrap().suggests = vec!["snow".into()];
        rules.powers.get_mut("rain").unwrap().flip_side.clear();
        rules.text.remove("why.bold");
        assert_eq!(check(&rules), ["power rain: needs a flip side", "wish river_dried: unknown power snow", "text: why.bold is missing"]);
        assert!(read::<sim::rules::Condition>("x.json", r#"{ "field": "watr" }"#).unwrap_err()[0].contains("unknown variant"));
    }
}
