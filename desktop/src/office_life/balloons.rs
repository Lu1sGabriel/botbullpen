//! Who has a balloon now, and which one.
//!
//! There are two kinds, and they never mix. The ones with [`Words`] only repeat what the agent told. The drawn ones are
//! invented, as the walks are, and so they never have a word.
//!
//! Something true about a person comes before both: the `!`, the `x` and the sleep. While somebody waits for the user,
//! nobody has any other, so that nothing moves around a permission request.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use botbullpen::agents::AgentKind;
use botbullpen::orchestration::Role;

use super::activity::Activity;
use super::facts::{OfficeFacts, Situation};
use super::look::Pose;
use super::ordinary_words::UserNames;
use super::rhythm::{
    ANSWER_AFTER, FRAME, LEAST_TIME_OF_A_SENTENCE, LEAST_TIME_OF_AN_ACTION, LISTENS_AFTER,
    LONGEST_READING_TIME, LONGEST_WAIT_OF_WORDS, READING_TIME_OF_A_LETTER, REST_BEAT,
    SHORTEST_READING_TIME, SMALL_TALK_BEATS, SMALL_TALK_TIME,
};
use super::scene::{Balloon, Scene, Spoken};
use super::words::Words;
use crate::messages::{Entry, MessageLog};
use crate::office_state::OfficeState;

/// What each agent told, for as long as somebody can still read it.
#[derive(Debug, Default)]
pub(super) struct Balloons {
    speakers: HashMap<Role, Speaker>,
    was_running: bool,
    /// Who told the words.
    team: Vec<(Role, AgentKind)>,
    /// No balloon shows them.
    user: UserNames,
}

#[derive(Debug, Default)]
struct Speaker {
    /// How many of the messages were already read.
    read: usize,
    /// Read since the last frame.
    new: Option<Arc<Words>>,
    /// The last thing that the agent said, and not what it did: the plan, the summary or the criticism.
    last_said: Option<Arc<Words>>,
    shown: Option<Shown>,
    /// They wait for the ones on the screen to be read. Only the newest ones are kept.
    next: Option<Waiting>,
}

#[derive(Debug)]
struct Shown {
    words: Arc<Words>,
    since: Duration,
    /// Of the balloon, which stays when other words take the place of these.
    time: TimeOnTheScreen,
}

impl Shown {
    fn can_change_at(&self) -> Duration {
        self.since
            + match *self.words {
                Words::Doing { .. } => LEAST_TIME_OF_AN_ACTION,
                Words::Said(_) => LEAST_TIME_OF_A_SENTENCE.min(reading_time(&self.words)),
            }
    }
}

#[derive(Debug)]
struct Waiting {
    words: Arc<Words>,
    since: Duration,
}

/// From when it appears until it is gone, small in the first frame and in the last one.
#[derive(Debug, Clone, Copy)]
struct TimeOnTheScreen {
    since: Duration,
    until: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    Small,
    Whole,
}

/// The moment of a frame, and when the next one is needed.
struct Clock {
    now: Duration,
    has_less_movement: bool,
    next_change: Option<Duration>,
}

impl Clock {
    fn changes_at(&mut self, moment: Duration) {
        if moment > self.now {
            self.next_change = Some(self.next_change.map_or(moment, |next| next.min(moment)));
        }
    }

    /// `None` before it appears and after it left.
    fn size_of(&mut self, time: TimeOnTheScreen) -> Option<Size> {
        let TimeOnTheScreen { since, until } = time;
        self.changes_at(since);
        self.changes_at(until);
        if !(since..until).contains(&self.now) {
            return None;
        }
        if self.has_less_movement {
            return Some(Size::Whole);
        }
        let (grown, shrinks) = (since + FRAME, until.saturating_sub(FRAME));
        self.changes_at(grown);
        self.changes_at(shrinks);
        Some(if (grown..shrinks).contains(&self.now) {
            Size::Whole
        } else {
            Size::Small
        })
    }
}

impl Balloons {
    /// Reads what is new in the messages. The words begin to count in the next [`put_in`](Self::put_in), which knows the
    /// time.
    pub(super) fn listen(&mut self, office: &OfficeState) {
        let is_running = office.is_running();
        let agent_of = |role| Some((role, office.assignment_of(role)?.agent));
        let team: Vec<_> = office.roles().into_iter().filter_map(agent_of).collect();
        // Who takes the place of another one never says the words of the one before.
        let is_another_team = team != self.team;
        if is_another_team || (is_running && !self.was_running) {
            self.speakers.clear();
        }
        // The last words of a run may come together with its end. After that the messages only change of person, when
        // somebody leaves the team, and that is not something that they say.
        let is_live = (is_running || self.was_running) && !is_another_team;
        self.was_running = is_running;
        for (role, agent) in &team {
            let Some(messages) = office.messages_of(*role) else {
                continue;
            };
            let speaker = self.speakers.entry(*role).or_default();
            if is_live {
                speaker.read(messages, *agent, &self.user);
            } else {
                speaker.read = count_of(messages);
            }
        }
        self.team = team;
    }

    /// Gives each person of the scene the balloon of this moment. Tells how long nothing of it changes, or `None` when
    /// nothing changes by itself.
    pub(super) fn put_in(
        &mut self,
        scene: &mut Scene,
        facts: &OfficeFacts,
        people: &HashMap<Role, Activity>,
        now: Duration,
    ) -> Option<Duration> {
        let needs_you = |role| facts.situation_of(role) == Some(Situation::NeedsYou);
        if !facts.has_balloons || facts.roles().any(needs_you) {
            for speaker in self.speakers.values_mut() {
                speaker.falls_silent();
            }
            return None;
        }
        let mut clock = Clock {
            now,
            has_less_movement: facts.has_less_movement,
            next_change: None,
        };
        let is_at_the_desk = |role| people.get(&role) == Some(&Activity::AtTheDesk);
        // Nobody talks to an empty chair.
        let conversations: Vec<Conversation> = people
            .iter()
            .filter_map(|(from, activity)| Conversation::of(*from, activity))
            .filter(|conversation| is_at_the_desk(conversation.to))
            .collect();
        for role in facts.roles() {
            // Who is not in the office, walks, waits or stopped has nothing to say now.
            let can_speak = is_at_the_desk(role)
                && matches!(
                    facts.situation_of(role),
                    Some(Situation::Working | Situation::Reading | Situation::Finished)
                );
            let spoken = self.spoken_by(role, can_speak, &conversations, &mut clock);
            scene.spoken.extend(spoken);
        }
        for conversation in &conversations {
            if let Some(answer) = conversation.answer(&mut clock) {
                give(scene, conversation.to, answer);
            }
        }
        // It is only decoration. The conversations are too, and without walks there is none.
        if !facts.has_less_movement {
            small_talk(scene, facts, people, &mut clock);
        }
        clock.next_change.map(|next| next.saturating_sub(now))
    }

    fn spoken_by(
        &mut self,
        role: Role,
        can_speak: bool,
        conversations: &[Conversation],
        clock: &mut Clock,
    ) -> Option<Spoken> {
        let speaker = self.speakers.entry(role).or_default();
        let of_the_messenger = conversations.iter().find(|one| one.from == role);
        let (words, size) = if let Some(conversation) = of_the_messenger {
            speaker.falls_silent();
            speaker.delivers(*conversation, clock)?
        } else if can_speak {
            // Who listens says nothing until the other one goes away.
            let listens = conversations.iter().any(|one| one.to == role);
            speaker.speaks(listens, clock)?
        } else {
            speaker.falls_silent();
            return None;
        };
        Some(Spoken {
            role,
            words,
            beside: of_the_messenger.map(|conversation| conversation.to),
            is_small: size == Size::Small,
        })
    }
}

/// Something true about the person stays.
fn give(scene: &mut Scene, role: Role, balloon: Balloon) {
    let mut characters = scene.characters.iter_mut();
    if let Some(character) = characters.find(|character| character.role == role) {
        character.balloon.get_or_insert(balloon);
    }
}

fn count_of(messages: &MessageLog) -> usize {
    messages.left_out() + messages.entries().len()
}

impl Speaker {
    fn read(&mut self, messages: &MessageLog, agent: AgentKind, user: &UserNames) {
        let count = count_of(messages);
        let new = count.saturating_sub(self.read);
        self.read = count;
        let entries = messages.entries();
        for entry in entries.range(entries.len().saturating_sub(new)..) {
            match entry {
                // It may tell that the tool was refused, so what the agent wanted to do is not said anymore.
                Entry::Program(_) => self.stops_doing(),
                Entry::Tool { name, summary } => {
                    self.new = Some(Arc::new(Words::doing(agent, name, summary, user)));
                }
                Entry::Agent(text) => {
                    if let Some(words) = Words::said(text, user).map(Arc::new) {
                        self.last_said = Some(Arc::clone(&words));
                        self.new = Some(words);
                    }
                }
            }
        }
    }

    fn stops_doing(&mut self) {
        let is_doing = |words: &Arc<Words>| matches!(**words, Words::Doing { .. });
        self.new.take_if(|words| is_doing(words));
        self.next.take_if(|next| is_doing(&next.words));
        self.shown.take_if(|shown| is_doing(&shown.words));
    }

    /// What was not read until now is not said later: it would be about another moment.
    fn falls_silent(&mut self) {
        self.new = None;
        self.next = None;
        self.shown = None;
    }

    /// The beginning of what the messenger wrote, beside the one who gets it.
    fn delivers(
        &self,
        conversation: Conversation,
        clock: &mut Clock,
    ) -> Option<(Arc<Words>, Size)> {
        let words = self.last_said.clone()?;
        let size = clock.size_of(conversation.time)?;
        Some((words, size))
    }

    /// The newest words, each one for long enough to be read or, when others come fast, at least to be seen.
    fn speaks(&mut self, listens: bool, clock: &mut Clock) -> Option<(Arc<Words>, Size)> {
        let now = clock.now;
        if let Some(words) = self.new.take() {
            self.next = Some(Waiting { words, since: now });
        }
        self.next
            .take_if(|next| now > next.since + LONGEST_WAIT_OF_WORDS);
        self.shown.take_if(|shown| now >= shown.time.until);
        if listens {
            self.shown = None;
            return None;
        }
        let can_change = |shown: &Shown| now >= shown.can_change_at();
        if self.shown.as_ref().is_none_or(can_change)
            && let Some(Waiting { words, .. }) = self.next.take()
        {
            let appeared = self.shown.as_ref().map_or(now, |shown| shown.time.since);
            let time = TimeOnTheScreen {
                since: appeared,
                until: now + reading_time(&words),
            };
            self.shown = Some(Shown {
                words,
                since: now,
                time,
            });
        }
        let shown = self.shown.as_ref()?;
        if self.next.is_some() {
            clock.changes_at(shown.can_change_at());
        }
        let size = clock.size_of(shown.time)?;
        Some((Arc::clone(&shown.words), size))
    }
}

fn reading_time(words: &Words) -> Duration {
    let letters = u32::try_from(words.letters()).unwrap_or(u32::MAX);
    READING_TIME_OF_A_LETTER
        .saturating_mul(letters)
        .clamp(SHORTEST_READING_TIME, LONGEST_READING_TIME)
}

/// A messenger beside the desk of who gets the sheet.
#[derive(Debug, Clone, Copy)]
struct Conversation {
    from: Role,
    to: Role,
    time: TimeOnTheScreen,
}

impl Conversation {
    fn of(from: Role, activity: &Activity) -> Option<Self> {
        match activity {
            Activity::HandingOver { to, since, until } => Some(Self {
                from,
                to: *to,
                time: TimeOnTheScreen {
                    since: *since,
                    until: *until,
                },
            }),
            _ => None,
        }
    }

    /// First who gets the sheet thinks about it, and then the answer.
    fn answer(self, clock: &mut Clock) -> Option<Balloon> {
        let TimeOnTheScreen { since, until } = self.time;
        let answers = since + ANSWER_AFTER;
        let size = clock.size_of(TimeOnTheScreen {
            since: since + LISTENS_AFTER,
            until,
        })?;
        clock.changes_at(answers);
        Some(match size {
            Size::Small => Balloon::Opening,
            Size::Whole if clock.now < answers => Balloon::Dots,
            // Nobody is glad with a rejection, but the sheet of it is taken.
            Size::Whole if matches!(self.from, Role::Reviewer(_)) => Balloon::Sheet,
            Size::Whole => {
                let options = [Balloon::ThumbsUp, Balloon::Sheet];
                one_of(options, (self.to, since.as_secs()))
            }
        })
    }
}

/// Now and then somebody who waits has a drawn balloon. One at a time, and it is all decided by the time and the roles:
/// the time is divided in parts, and in each one a single person has their turn, whether they are there and wait or not.
fn small_talk(
    scene: &mut Scene,
    facts: &OfficeFacts,
    people: &HashMap<Role, Activity>,
    clock: &mut Clock,
) {
    let waits = |role| facts.situation_of(role) == Some(Situation::Waiting);
    if !facts.roles().any(waits) {
        return;
    }
    let part = clock.now.as_nanos() / (REST_BEAT * SMALL_TALK_BEATS).as_nanos();
    let Ok(part) = u32::try_from(part) else {
        return;
    };
    clock.changes_at(start_of_the_talk(part + 1));
    let Some(role) = facts.roles().max_by_key(|role| chance((role, part))) else {
        return;
    };
    // Not in the moment when the program opens.
    let is_there = people.get(&role).is_some_and(Activity::is_at_rest);
    if part == 0 || !waits(role) || !is_there {
        return;
    }
    let since = start_of_the_talk(part);
    let Some(size) = clock.size_of(TimeOnTheScreen {
        since,
        until: since + SMALL_TALK_TIME,
    }) else {
        return;
    };
    let mut characters = scene.characters.iter();
    let drinks = characters.any(|one| one.role == role && one.pose == Pose::DrinkingCoffee);
    // One after the other is never the same.
    let balloon = match size {
        Size::Small => Balloon::Opening,
        Size::Whole if part % 2 == 1 => one_of([Balloon::Laugh, Balloon::Idea], (role, part)),
        Size::Whole if drinks => Balloon::Coffee,
        Size::Whole => one_of([Balloon::Coffee, Balloon::MusicNote], (role, part)),
    };
    give(scene, role, balloon);
}

/// Always together with a breath, for which the office at rest already draws a frame.
fn start_of_the_talk(part: u32) -> Duration {
    // Never in the last beat, so that nobody begins when another one leaves.
    let beat = u32::try_from(chance(part) % u64::from(SMALL_TALK_BEATS - 1)).unwrap_or_default();
    REST_BEAT * (part.saturating_mul(SMALL_TALK_BEATS).saturating_add(beat))
}

/// It looks like chance, and it is always the same for the same thing.
fn chance(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

fn one_of([first, second]: [Balloon; 2], what: impl Hash) -> Balloon {
    if chance(what).is_multiple_of(2) {
        first
    } else {
        second
    }
}
