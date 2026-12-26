//! The drawing of the office: flat shapes in one mesh, which Bevy draws behind the bars and the texts.
//!
//! The shapes are in the coordinates of egui, so each one is exactly where its text is. The drawing is made
//! again in each frame, which is a few hundred points, and goes to the graphics card only when it
//! changed.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite_render::AlphaMode2d;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{Color32, Pos2, Rect, pos2, vec2};
use bevy_egui::{EguiContexts, EguiPostUpdateSet};

use super::office_layout::Direction;
use super::theme::{DeskColors, Tokens};

/// How many straight lines make a corner.
const CORNER_STEPS: u8 = 6;
const CIRCLE_STEPS: u8 = 32;

/// Below this width a desk has only its texts.
const LEAST_WIDTH_WITH_OBJECTS: f32 = 200.0;
/// The part of the desk at the left that has the objects, for the texts to start after it.
const OBJECTS_WIDTH: f32 = 66.0;
const EDGE: f32 = 3.0;

/// The resource that the screen fills in each frame, and the systems that show it.
pub(super) fn add_drawing(app: &mut App) {
    app.init_resource::<Drawing>()
        .add_systems(Startup, prepare_drawing)
        .add_systems(
            PostUpdate,
            show_drawing
                .after(EguiPostUpdateSet::EndPass)
                .before(TransformSystems::Propagate),
        );
}

#[derive(Component)]
struct Furniture;

fn prepare_drawing(
    mut commands: Commands,
    drawing: Res<Drawing>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn((
        Furniture,
        Mesh2d(meshes.add(drawing.to_mesh())),
        MeshMaterial2d(materials.add(ColorMaterial {
            alpha_mode: AlphaMode2d::Blend,
            ..default()
        })),
        // It is always on the screen, and its limits change with the drawing.
        NoFrustumCulling,
    ));
}

/// Gives the drawing of this frame to Bevy. egui counts from the top left corner and down, and Bevy from the
/// center and up.
fn show_drawing(
    mut contexts: EguiContexts,
    drawing: Res<Drawing>,
    window: Single<&Window, With<PrimaryWindow>>,
    furniture: Single<(&Mesh2d, &mut Transform), With<Furniture>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shown: Local<Drawing>,
) -> Result {
    let zoom = contexts.ctx_mut()?.zoom_factor();
    let (mesh, mut transform) = furniture.into_inner();
    transform.set_if_neq(Transform {
        translation: Vec3::new(-window.width() / 2.0, window.height() / 2.0, 0.0),
        scale: Vec3::new(zoom, -zoom, 1.0),
        ..default()
    });
    if *shown != *drawing {
        meshes.insert(mesh.id(), drawing.to_mesh())?;
        shown.clone_from(&drawing);
    }
    Ok(())
}

/// Convex shapes, each one over the ones before it.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub(super) struct Drawing {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    triangles: Vec<u32>,
}

/// How a desk looks now. The last three go from 0 to 1.
#[derive(Debug, Clone, Copy)]
pub(super) struct DeskLook {
    pub(super) is_working: f32,
    pub(super) needs_you: f32,
    pub(super) is_open: f32,
}

impl Drawing {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn rug(&mut self, rug: Rect, tokens: &Tokens) {
        self.rounded(rug, 14.0, tokens.rug);
    }

    /// Shows to which group the work goes next.
    pub(super) fn arrow(&mut self, center: Pos2, direction: Direction, tokens: &Tokens) {
        let corners = match direction {
            Direction::Right => [vec2(-5.0, -8.0), vec2(6.0, 0.0), vec2(-5.0, 8.0)],
            Direction::Down => [vec2(8.0, -5.0), vec2(0.0, 6.0), vec2(-8.0, -5.0)],
        };
        self.convex(corners.map(|corner| center + corner), tokens.ink_muted);
    }

    pub(super) fn desk(&mut self, desk: Rect, look: DeskLook, tokens: &Tokens) {
        let colors = &tokens.desk;
        if look.is_open > 0.0 {
            let ring = desk.expand(2.0 + tokens.focus_width);
            self.rounded(ring, 13.0, faded(tokens.focus, look.is_open));
            self.rounded(desk.expand(2.0), 11.0, tokens.rug);
        }
        self.rounded(desk, 9.0, colors.edge);
        if look.needs_you > 0.0 {
            self.rounded(desk, 9.0, faded(tokens.attention, look.needs_you));
        }
        // The frame of who needs the user is also thicker, so it is not only a color.
        let edge = EDGE + 3.0 * look.needs_you;
        self.rounded(desk.shrink(edge), 7.0, colors.top);
        if has_objects(desk) {
            self.objects(desk, look, colors);
        }
    }

    /// The chair, the keyboard and the monitor, seen from above.
    fn objects(&mut self, desk: Rect, look: DeskLook, colors: &DeskColors) {
        let middle = pos2(desk.left() + 12.0, desk.center().y);
        let at = |x: f32, width: f32, height: f32| {
            Rect::from_center_size(middle + vec2(x, 0.0), vec2(width, height))
        };
        if look.is_working > 0.0 {
            // The light of the screen on the desk, below everything.
            let light = [
                middle + vec2(42.0, -24.0),
                middle + vec2(42.0, 24.0),
                middle + vec2(18.0, 33.0),
                middle + vec2(18.0, -33.0),
            ];
            self.convex(light, faded(colors.working, 0.3 * look.is_working));
        }
        // The person would sit at the left, looking at the screen.
        self.rounded(at(5.0, 20.0, 32.0), 8.0, colors.chair);
        self.rounded(at(-3.0, 5.0, 24.0), 2.5, colors.chair_back);
        self.rounded(at(26.0, 9.0, 32.0), 2.0, colors.object);
        self.rounded(at(47.0, 6.0, 16.0), 2.0, colors.object);
        self.rounded(at(42.5, 5.0, 50.0), 2.0, colors.screen_off);
        if look.is_working > 0.0 {
            let glass = at(41.0, 3.0, 46.0);
            self.rounded(glass, 1.5, faded(colors.working, look.is_working));
        }
        let cup = pos2(desk.left() + 30.0, desk.bottom() - 20.0);
        self.circle(cup, 6.0, colors.object);
        self.circle(cup, 4.0, colors.chair);
    }

    fn rounded(&mut self, rect: Rect, radius: f32, color: Color32) {
        let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
        let inner = rect.shrink(radius);
        let corners = [
            (inner.right_bottom(), 0.0),
            (inner.left_bottom(), 1.0),
            (inner.left_top(), 2.0),
            (inner.right_top(), 3.0),
        ];
        let points = corners.into_iter().flat_map(|(center, quarter)| {
            (0..=CORNER_STEPS).map(move |step| {
                let part = f32::from(step) / f32::from(CORNER_STEPS);
                around(center, radius, (quarter + part) * FRAC_PI_2)
            })
        });
        self.convex(points, color);
    }

    fn circle(&mut self, center: Pos2, radius: f32, color: Color32) {
        let points = (0..CIRCLE_STEPS).map(|step| {
            around(
                center,
                radius,
                TAU * f32::from(step) / f32::from(CIRCLE_STEPS),
            )
        });
        self.convex(points, color);
    }

    fn convex(&mut self, points: impl IntoIterator<Item = Pos2>, color: Color32) {
        let color = bevy_color(color).to_linear().to_f32_array();
        // Far below what an index holds: see the size of a team in the settings.
        let first = u32::try_from(self.points.len()).unwrap_or(u32::MAX);
        let mut next = first;
        for point in points {
            self.points.push([point.x, point.y, 0.0]);
            self.colors.push(color);
            if next >= first.saturating_add(2) {
                self.triangles.extend([first, next - 1, next]);
            }
            next = next.saturating_add(1);
        }
    }

    pub(super) fn to_mesh(&self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone())
        .with_inserted_indices(Indices::U32(self.triangles.clone()))
    }
}

fn has_objects(desk: Rect) -> bool {
    desk.width() >= LEAST_WIDTH_WITH_OBJECTS
}

/// Where the texts of a desk go.
pub(super) fn text_area(desk: Rect) -> Rect {
    let left = if has_objects(desk) {
        OBJECTS_WIDTH + 6.0
    } else {
        14.0
    };
    Rect::from_min_max(desk.min + vec2(left, 12.0), desk.max - vec2(12.0, 12.0))
}

fn around(center: Pos2, radius: f32, angle: f32) -> Pos2 {
    center + vec2(angle.cos(), angle.sin()) * radius
}

fn faded(color: Color32, amount: f32) -> Color32 {
    color.gamma_multiply(amount)
}

pub(super) fn bevy_color(color: Color32) -> Color {
    let [red, green, blue, alpha] = color.to_srgba_unmultiplied();
    Color::srgba_u8(red, green, blue, alpha)
}
