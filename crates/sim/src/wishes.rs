//! Villages ask for things that are really happening to them (TDD-04 section 2).

use crate::{
    clock::TICKS_PER_YEAR,
    events::{Event, Reason, WishEnding},
    rules::Outcome,
    state::{VillageId, Wish, WishId},
    will::HOME,
    world::{World, years},
};

/// Villages forget what they asked for after this many years.
pub const LONGEST_REST: f32 = 30.0;

impl World {
    pub(crate) fn update_wishes(&mut self) {
        let rules = self.rules.clone();
        let reading = self.state.reading;
        let mut closing = Vec::new();
        for i in 0..self.state.wishes.len() {
            if reading != Some(self.state.wishes[i].id) {
                self.state.wishes[i].left -= 1;
            }
            let wish = &self.state.wishes[i];
            let village = self.state.village(wish.village).expect("wishes close when their village goes");
            let condition = rules.wishes[&wish.kind].granted_if;
            if condition.holds(self.read(village, condition.field)) {
                closing.push((wish.id, Some(if wish.helped { WishEnding::Granted } else { WishEnding::Eased })));
            } else if wish.left == 0 {
                closing.push((wish.id, None));
            }
        }
        for (id, ending) in closing {
            match ending {
                Some(ending) => self.finish_wish(id, ending),
                None => self.ignore_wish(id),
            }
        }
        if self.state.tick.is_multiple_of(TICKS_PER_YEAR / 2) && self.state.wishes.len() < rules.balance.wish.max_open {
            self.make_wish();
        }
    }

    /// Opens the most pressing wish, if any is pressing enough.
    fn make_wish(&mut self) {
        let rules = self.rules.clone();
        let tick = self.state.tick;
        let since = |t: u64| (tick - t) as f32 / TICKS_PER_YEAR as f32;
        let mut best: Option<(f32, VillageId, &String)> = None;
        for v in &self.state.villages {
            if self.state.wishes.iter().any(|w| w.village == v.id) {
                continue;
            }
            for (kind, wish) in &rules.wishes {
                let rested = v.asked.iter().all(|(t, k)| k != kind || since(*t) >= wish.rest_years);
                if !rested || !wish.when.iter().all(|c| c.holds(self.read(v, c.field))) {
                    continue;
                }
                let urgency = 50.0 + 50.0 * wish.when[0].depth(self.read(v, wish.when[0].field));
                let waited = v.asked.iter().map(|(t, _)| since(*t)).fold(10.0, f32::min) * 3.0;
                let variety = if self.state.recent_wishes.contains(kind) { 0.0 } else { 15.0 };
                let score = urgency + waited + variety;
                if score >= rules.balance.wish.threshold && best.is_none_or(|b| score > b.0) {
                    best = Some((score, v.id, kind));
                }
            }
        }
        let Some((_, village, kind)) = best else { return };
        let id = self.new_id();
        let k = self.index(village).expect("found above");
        let asked = &mut self.state.villages[k].asked;
        asked.retain(|(t, _)| since(*t) < LONGEST_REST);
        asked.push((tick, kind.clone()));
        self.state.recent_wishes.push(kind.clone());
        if self.state.recent_wishes.len() > 2 {
            self.state.recent_wishes.remove(0);
        }
        self.state.wishes.push(Wish { id, village, kind: kind.clone(), left: years(rules.balance.wish.open_years), helped: false });
        self.events.push(Event::WishOpened { wish: id, village, kind: kind.clone() });
    }

    /// The trouble is over, with or without the player.
    fn finish_wish(&mut self, id: WishId, ending: WishEnding) {
        let rules = self.rules.clone();
        let Some(wish) = self.take_wish(id) else { return };
        let k = self.index(wish.village).expect("wishes close when their village goes");
        let text = if ending == WishEnding::Granted {
            for change in &rules.wishes[&wish.kind].if_granted {
                self.change(k, change.field, change.amount);
            }
            // The gift that granted it should not count against itself.
            let crowding = self.gift_crowding(k, 1);
            self.change_grit(k, -rules.balance.grit.wish_granted * crowding, Reason::GritWish);
            rules.text["wish.granted"].clone()
        } else {
            rules.wishes[&wish.kind].eased.clone()
        };
        self.close(wish, ending, text);
    }

    /// Time ran out, or the player said no. Tough villages usually manage by themselves (WSH-4).
    pub(crate) fn ignore_wish(&mut self, id: WishId) {
        let rules = self.rules.clone();
        let Some(wish) = self.take_wish(id) else { return };
        let k = self.index(wish.village).expect("wishes close when their village goes");
        let kind = &rules.wishes[&wish.kind];
        let chance = rules.balance.wish.alone_base + rules.balance.wish.alone_grit * self.state.villages[k].grit / 100.0;
        let alone = self.state.random.wishes.chance(chance);
        let outcome = if alone { &kind.alone } else { self.pick_outcome(&kind.otherwise, k != HOME) };
        for change in &outcome.changes {
            self.change(k, change.field, change.amount);
        }
        if outcome.moves {
            self.move_away(k);
        }
        if alone {
            self.change_grit(k, rules.balance.grit.solved_alone, Reason::GritAlone);
        }
        self.close(wish, if alone { WishEnding::Alone } else { WishEnding::Unsolved }, outcome.text.clone());
    }

    /// The first village never packs up and leaves, so the player always has a home to come back to.
    fn pick_outcome<'a>(&mut self, outcomes: &'a [Outcome], may_move: bool) -> &'a Outcome {
        let outcomes: Vec<&Outcome> = outcomes.iter().filter(|o| may_move || !o.moves).collect();
        let total: f32 = outcomes.iter().map(|o| o.weight).sum();
        let mut roll = self.state.random.wishes.range(0.0, total);
        outcomes
            .iter()
            .find(|o| {
                roll -= o.weight;
                roll < 0.0
            })
            .unwrap_or(&outcomes[outcomes.len() - 1])
    }

    fn take_wish(&mut self, id: WishId) -> Option<Wish> {
        let i = self.state.wishes.iter().position(|w| w.id == id)?;
        if self.state.reading == Some(id) {
            self.state.reading = None;
        }
        Some(self.state.wishes.remove(i))
    }

    fn close(&mut self, wish: Wish, ending: WishEnding, text: String) {
        self.events.push(Event::WishClosed { wish: wish.id, village: wish.village, kind: wish.kind, ending, text });
    }

    /// For villages that no longer exist.
    pub(crate) fn close_wishes_of(&mut self, village: VillageId) {
        while let Some(id) = self.state.wishes.iter().find(|w| w.village == village).map(|w| w.id) {
            let text = self.rules.text["wish.gone"].clone();
            let wish = self.take_wish(id).expect("just found");
            self.close(wish, WishEnding::Unsolved, text);
        }
    }
}
