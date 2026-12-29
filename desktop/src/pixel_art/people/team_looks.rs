//! The looks that the user chose, one for each place of the team.

use botbullpen::orchestration::{Role, RunSettings};
use serde::Serialize;
use serde_json::Value;

use super::looks::PersonLook;

/// `None`, or a place that is not in the list, is the look that the role always had.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TeamLooks {
    orchestrator: Option<PersonLook>,
    implementers: Vec<Option<PersonLook>>,
    reviewers: Vec<Option<PersonLook>>,
}

impl TeamLooks {
    /// How somebody of the team looks now.
    #[must_use]
    pub fn of(&self, role: Role) -> PersonLook {
        let chosen = match role {
            Role::Orchestrator => self.orchestrator,
            Role::Implementer(number) => chosen_in(&self.implementers, number),
            Role::Reviewer(number) => chosen_in(&self.reviewers, number),
        };
        chosen.unwrap_or_else(|| PersonLook::of(role))
    }

    /// The look that the role always had is the same as no choice.
    pub fn choose(&mut self, role: Role, look: PersonLook) {
        let chosen = (look != PersonLook::of(role)).then_some(look);
        let (list, number) = match role {
            Role::Orchestrator => {
                self.orchestrator = chosen;
                return;
            }
            Role::Implementer(number) => (&mut self.implementers, number),
            Role::Reviewer(number) => (&mut self.reviewers, number),
        };
        // The roles count from 1.
        let Some(index) = number.checked_sub(1) else {
            return;
        };
        if list.len() <= index {
            list.resize(number, None);
        }
        list[index] = chosen;
    }

    /// Somebody left the team, and who comes after gets another number. A look that was chosen goes with its person.
    pub(crate) fn remove(&mut self, role: Role) {
        let (list, number) = match role {
            Role::Orchestrator => return,
            Role::Implementer(number) => (&mut self.implementers, number),
            Role::Reviewer(number) => (&mut self.reviewers, number),
        };
        if (1..=list.len()).contains(&number) {
            list.remove(number - 1);
        }
    }

    /// What the settings file says. Something that this program does not know only takes away the choice of that part: it is
    /// a drawing, and never costs the user the other settings. Who is not in the team is left out, or somebody who joins it
    /// later would come with that look.
    pub(crate) fn read(stored: &Value, team: &RunSettings) -> Self {
        let list = |name: &str, role: fn(usize) -> Role, count: usize| {
            let stored = stored.get(name).and_then(Value::as_array);
            let looks = stored.into_iter().flatten().take(count).enumerate();
            looks
                .map(|(index, look)| PersonLook::read(role(index + 1), look))
                .collect()
        };
        Self {
            orchestrator: stored
                .get("orchestrator")
                .and_then(|look| PersonLook::read(Role::Orchestrator, look)),
            implementers: list("implementers", Role::Implementer, team.implementers.len()),
            reviewers: list("reviewers", Role::Reviewer, team.reviewers.len()),
        }
    }
}

fn chosen_in(list: &[Option<PersonLook>], number: usize) -> Option<PersonLook> {
    list.get(number.checked_sub(1)?).copied().flatten()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SECOND: Role = Role::Implementer(2);
    const THIRD: Role = Role::Implementer(3);

    fn a_look(role: Role) -> PersonLook {
        PersonLook::by_chance(role, 5)
    }

    fn team(implementers: usize, reviewers: usize) -> RunSettings {
        let mut team = RunSettings::default();
        let (one, other) = (team.implementers[0].clone(), team.reviewers[0].clone());
        team.implementers = vec![one; implementers];
        team.reviewers = vec![other; reviewers];
        team
    }

    #[test]
    fn without_a_choice_everybody_looks_as_always() {
        let looks = TeamLooks::default();
        for role in [Role::Orchestrator, SECOND, Role::Reviewer(40)] {
            assert_eq!(looks.of(role), PersonLook::of(role));
        }
    }

    #[test]
    fn a_choice_is_only_of_one_person() {
        for role in [Role::Orchestrator, THIRD, Role::Reviewer(2)] {
            let mut looks = TeamLooks::default();
            looks.choose(role, a_look(role));
            assert_eq!(looks.of(role), a_look(role));
            for other in [
                Role::Orchestrator,
                SECOND,
                THIRD,
                Role::Reviewer(2),
                Role::Reviewer(3),
            ] {
                assert!(other == role || looks.of(other) == PersonLook::of(other));
            }
            looks.choose(role, PersonLook::of(role));
            assert_eq!(looks.of(role), PersonLook::of(role));
        }
    }

    #[test]
    fn a_look_goes_with_its_person_when_another_one_leaves() {
        let mut looks = TeamLooks::default();
        looks.choose(THIRD, a_look(THIRD));
        looks.choose(Role::Reviewer(1), a_look(Role::Reviewer(1)));
        looks.remove(Role::Implementer(1));
        assert_eq!(looks.of(SECOND), a_look(THIRD));
        assert_eq!(looks.of(THIRD), PersonLook::of(THIRD));
        looks.remove(SECOND);
        assert_eq!(looks.of(SECOND), PersonLook::of(SECOND));
        looks.remove(Role::Implementer(9));
        assert_eq!(looks.of(Role::Reviewer(1)), a_look(Role::Reviewer(1)));
    }

    #[test]
    fn what_was_stored_is_read_again_only_for_who_is_in_the_team() {
        let mut looks = TeamLooks::default();
        for role in [Role::Orchestrator, SECOND, THIRD, Role::Reviewer(1)] {
            looks.choose(role, a_look(role));
        }
        let stored = serde_json::to_value(&looks).unwrap();
        assert_eq!(TeamLooks::read(&stored, &team(3, 1)), looks);
        let of_a_smaller_team = TeamLooks::read(&stored, &team(2, 1));
        assert_eq!(of_a_smaller_team.of(SECOND), a_look(SECOND));
        assert_eq!(of_a_smaller_team.of(THIRD), PersonLook::of(THIRD));
    }

    #[test]
    fn something_strange_in_the_file_is_no_choice() {
        for stored in [
            json!(null),
            json!("all of them"),
            json!([1]),
            json!({"implementers": 3, "reviewers": {"a": 1}, "orchestrator": []}),
            json!({"implementers": [null, 3, "Bun"]}),
        ] {
            let looks = TeamLooks::read(&stored, &team(3, 3));
            for role in [Role::Orchestrator, SECOND, THIRD, Role::Reviewer(1)] {
                assert_eq!(looks.of(role), PersonLook::of(role), "{stored}");
            }
        }
    }
}
