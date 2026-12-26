//! Where each thing of the office is, for the space that the bars and the panel leave.
//!
//! The work goes from the orchestrator to the implementers and then to the reviewers, so each group is on a rug
//! of its own, in this order: side by side, or one below the other when the space is narrow. What does not
//! fit is reached by scrolling, and a desk is never too small to read.

use bevy_egui::egui::{Pos2, Rect, Vec2, pos2, vec2};
use botbullpen::orchestration::Role;

/// The narrowest and the lowest desk that can be read.
const LEAST_DESK: Vec2 = vec2(236.0, 112.0);
const LARGEST_DESK: Vec2 = vec2(340.0, 136.0);
const ADD_BUTTON_HEIGHT: f32 = 34.0;

const MARGIN: f32 = 16.0;
/// Between two rugs, with room for the arrow.
const RUG_GAP: f32 = 32.0;
const RUG_PADDING: f32 = 12.0;
const DESK_GAP: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Orchestrator,
    Implementers,
    Reviewers,
}

impl Group {
    const IN_ORDER: [Self; 3] = [Self::Orchestrator, Self::Implementers, Self::Reviewers];

    fn has(self, role: Role) -> bool {
        self == match role {
            Role::Orchestrator => Self::Orchestrator,
            Role::Implementer(_) => Self::Implementers,
            Role::Reviewer(_) => Self::Reviewers,
        }
    }

    /// Always a single orchestrator.
    fn can_grow(self) -> bool {
        self != Self::Orchestrator
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    Right,
    Down,
}

/// Every position starts at the top left corner of the office.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct OfficeLayout {
    pub(super) rugs: Vec<Rect>,
    /// The center of each arrow between two rugs.
    pub(super) arrows: Vec<Pos2>,
    pub(super) direction: Direction,
    pub(super) desks: Vec<(Role, Rect)>,
    pub(super) add_buttons: Vec<(Group, Rect)>,
    /// At least the given space. More than it when there is something to scroll.
    pub(super) size: Vec2,
}

pub(super) fn arrange(roles: &[Role], space: Vec2) -> OfficeLayout {
    let groups = Group::IN_ORDER.map(|group| {
        let desks: Vec<Role> = roles
            .iter()
            .copied()
            .filter(|role| group.has(*role))
            .collect();
        (group, desks)
    });
    let width_for_desks = space.x - 2.0 * MARGIN - 2.0 * RUG_GAP - 6.0 * RUG_PADDING;
    if width_for_desks / 3.0 >= LEAST_DESK.x {
        side_by_side(&groups, width_for_desks / 3.0, space)
    } else {
        one_below_the_other(&groups, space)
    }
}

type Groups = [(Group, Vec<Role>); 3];

fn side_by_side(groups: &Groups, width: f32, space: Vec2) -> OfficeLayout {
    let most_desks = groups
        .iter()
        .map(|(_, desks)| desks.len())
        .max()
        .unwrap_or_default();
    let least_height = rug_height(most_desks, LEAST_DESK.y, true) + 2.0 * MARGIN;
    let extra_height = (space.y - least_height).max(0.0) / count(most_desks.max(1));
    let desk = vec2(width, LEAST_DESK.y + extra_height).min(LARGEST_DESK);

    let rug_width = desk.x + 2.0 * RUG_PADDING;
    let mut layout = empty(Direction::Right, vec2(space.x, space.y.max(least_height)));
    let mut left = (space.x - 3.0 * rug_width - 2.0 * RUG_GAP) / 2.0;
    let middle = layout.size.y / 2.0;
    for (group, desks) in groups {
        let height = rug_height(desks.len(), desk.y, group.can_grow());
        let rug = Rect::from_min_size(pos2(left, middle - height / 2.0), vec2(rug_width, height));
        furnish(&mut layout, rug, *group, desks, desk, 1);
        left = rug.right() + RUG_GAP;
        layout
            .arrows
            .push(pos2(rug.right() + RUG_GAP / 2.0, middle));
    }
    layout.arrows.pop();
    layout
}

fn one_below_the_other(groups: &Groups, space: Vec2) -> OfficeLayout {
    let inner_width = (space.x - 2.0 * MARGIN - 2.0 * RUG_PADDING).max(1.0);
    let columns = columns_in(inner_width);
    let width = (inner_width - DESK_GAP * count(columns - 1)) / count(columns);
    let desk = vec2(width.min(LARGEST_DESK.x), LEAST_DESK.y);

    let mut layout = empty(Direction::Down, space);
    let mut top = MARGIN;
    for (group, desks) in groups {
        let height = rug_height(desks.len().div_ceil(columns), desk.y, group.can_grow());
        let rug = Rect::from_min_size(
            pos2(MARGIN, top),
            vec2(inner_width + 2.0 * RUG_PADDING, height),
        );
        furnish(&mut layout, rug, *group, desks, desk, columns);
        top = rug.bottom() + RUG_GAP;
        layout
            .arrows
            .push(pos2(rug.center().x, rug.bottom() + RUG_GAP / 2.0));
        layout.size.y = space.y.max(rug.bottom() + MARGIN);
    }
    layout.arrows.pop();
    layout
}

/// At least one, however narrow the office is. A wider one has the groups side by side.
fn columns_in(width: f32) -> usize {
    [3, 2]
        .into_iter()
        .find(|columns| LEAST_DESK.x * count(*columns) + DESK_GAP * count(columns - 1) <= width)
        .unwrap_or(1)
}

fn empty(direction: Direction, size: Vec2) -> OfficeLayout {
    OfficeLayout {
        rugs: Vec::new(),
        arrows: Vec::new(),
        direction,
        desks: Vec::new(),
        add_buttons: Vec::new(),
        size,
    }
}

fn rug_height(rows: usize, desk_height: f32, has_add_button: bool) -> f32 {
    let rows = rows.max(1);
    let desks = desk_height * count(rows) + DESK_GAP * count(rows - 1);
    let add_button = if has_add_button {
        DESK_GAP + ADD_BUTTON_HEIGHT
    } else {
        0.0
    };
    2.0 * RUG_PADDING + desks + add_button
}

/// Puts the desks of the group on its rug, and the button that adds one more below them.
fn furnish(
    layout: &mut OfficeLayout,
    rug: Rect,
    group: Group,
    desks: &[Role],
    desk: Vec2,
    columns: usize,
) {
    let start = rug.min + Vec2::splat(RUG_PADDING);
    let place = |index: usize| {
        let (column, row) = (count(index % columns), count(index / columns));
        start + vec2(column * (desk.x + DESK_GAP), row * (desk.y + DESK_GAP))
    };
    layout.rugs.push(rug);
    layout.desks.extend(
        desks
            .iter()
            .enumerate()
            .map(|(index, role)| (*role, Rect::from_min_size(place(index), desk))),
    );
    if group.can_grow() {
        let bottom = rug.bottom() - RUG_PADDING;
        let button = Rect::from_min_max(
            pos2(start.x, bottom - ADD_BUTTON_HEIGHT),
            pos2(start.x + desk.x, bottom),
        );
        layout.add_buttons.push((group, button));
    }
}

/// The team has a few people, far below what an `f32` counts exactly.
#[expect(clippy::cast_precision_loss)]
fn count(number: usize) -> f32 {
    number as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is left at 1024 x 640, with both bars.
    const LEAST_SPACE: Vec2 = vec2(1024.0, 456.0);

    fn team(implementers: usize, reviewers: usize) -> Vec<Role> {
        let mut roles = vec![Role::Orchestrator];
        roles.extend((1..=implementers).map(Role::Implementer));
        roles.extend((1..=reviewers).map(Role::Reviewer));
        roles
    }

    fn desk_of(layout: &OfficeLayout, role: Role) -> Rect {
        layout
            .desks
            .iter()
            .find(|(owner, _)| *owner == role)
            .unwrap()
            .1
    }

    fn assert_is_sound(layout: &OfficeLayout, roles: &[Role], space: Vec2) {
        let owners: Vec<Role> = layout.desks.iter().map(|(role, _)| *role).collect();
        assert_eq!(owners, roles);
        assert_eq!(layout.rugs.len(), 3);
        assert_eq!(layout.arrows.len(), 2);
        assert_eq!(layout.add_buttons.len(), 2);

        let office = Rect::from_min_size(Pos2::ZERO, layout.size);
        assert!(layout.size.x <= space.x, "nothing is cut at the side");
        assert!(layout.size.y >= space.y);

        let places: Vec<Rect> = layout
            .desks
            .iter()
            .map(|(_, rect)| *rect)
            .chain(layout.add_buttons.iter().map(|(_, rect)| *rect))
            .collect();
        for (index, place) in places.iter().enumerate() {
            assert!(
                layout.rugs.iter().any(|rug| rug.contains_rect(*place)),
                "{place:?} is out of its rug"
            );
            assert!(office.contains_rect(*place));
            for other in &places[..index] {
                assert!(!place.intersects(*other), "{place:?} and {other:?}");
            }
        }
        for (_, desk) in &layout.desks {
            assert!(desk.height() >= LEAST_DESK.y);
        }
    }

    #[test]
    fn three_of_each_fit_in_the_smallest_window() {
        let roles = team(3, 3);
        let layout = arrange(&roles, LEAST_SPACE);
        assert_is_sound(&layout, &roles, LEAST_SPACE);
        assert_eq!(layout.size, LEAST_SPACE, "nothing to scroll");
        assert_eq!(layout.direction, Direction::Right);
        assert!(desk_of(&layout, Role::Implementer(3)).width() >= LEAST_DESK.x);
    }

    #[test]
    fn the_work_goes_from_left_to_right() {
        let layout = arrange(&team(1, 2), LEAST_SPACE);
        let (orchestrator, implementer, reviewer) = (
            desk_of(&layout, Role::Orchestrator),
            desk_of(&layout, Role::Implementer(1)),
            desk_of(&layout, Role::Reviewer(1)),
        );
        assert!(orchestrator.right() < layout.arrows[0].x);
        assert!(layout.arrows[0].x < implementer.left());
        assert!(implementer.right() < layout.arrows[1].x);
        assert!(layout.arrows[1].x < reviewer.left());
    }

    #[test]
    fn a_larger_team_scrolls() {
        let roles = team(8, 5);
        let layout = arrange(&roles, LEAST_SPACE);
        assert_is_sound(&layout, &roles, LEAST_SPACE);
        assert!(layout.size.y > LEAST_SPACE.y);
    }

    /// With the panel open, which takes a part of the width.
    #[test]
    fn a_narrow_office_has_one_group_below_the_other() {
        for width in [280.0, 600.0, 800.0] {
            let space = vec2(width, 456.0);
            let roles = team(3, 3);
            let layout = arrange(&roles, space);
            assert_is_sound(&layout, &roles, space);
            assert_eq!(layout.direction, Direction::Down);
            assert!(layout.rugs[0].bottom() < layout.rugs[1].top());
            assert!(layout.rugs[1].bottom() < layout.rugs[2].top());
        }
    }

    #[test]
    fn a_large_window_does_not_stretch_the_desks() {
        let space = vec2(2560.0, 1300.0);
        let roles = team(3, 3);
        let layout = arrange(&roles, space);
        assert_is_sound(&layout, &roles, space);
        for (_, desk) in &layout.desks {
            assert!(desk.width() <= LARGEST_DESK.x && desk.height() <= LARGEST_DESK.y);
        }
        // The office stays in the middle.
        let middle = layout.rugs[1].center();
        assert!((middle - (space / 2.0).to_pos2()).length() < 1.0);
    }

    /// While the user changes the size of the window, for example.
    #[test]
    fn no_space_is_not_a_failure() {
        let layout = arrange(&team(1, 1), Vec2::ZERO);
        assert!(
            layout
                .desks
                .iter()
                .all(|(_, desk)| desk.is_finite() && desk.is_positive())
        );
    }
}
