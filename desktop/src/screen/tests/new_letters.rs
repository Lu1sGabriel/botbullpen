//! What egui gives to the graphics card is told to it in the same frame, or a window that sleeps right after shows a text
//! without its new letters.

use bevy::asset::AssetPlugin;
use bevy_egui::EguiPostUpdateSet;

use super::*;

/// The image of the letters that egui changed in this frame.
#[derive(Resource, Default)]
struct ImageOfTheLetters(Handle<Image>);

/// Without a graphics card: from the place where `bevy_egui` changes its image to the one where Bevy tells about it.
#[test]
fn new_letters_are_told_in_their_own_frame() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<ImageOfTheLetters>()
        .add_systems(
            PostUpdate,
            change_the_letters.in_set(EguiPostUpdateSet::PostProcessOutput),
        );
    add_drawing(&mut app);
    for frame in 0..20 {
        app.update();
        let image = app.world().resource::<ImageOfTheLetters>().0.id();
        let events = app.world().resource::<Messages<AssetEvent<Image>>>();
        let mut events = events.iter_current_update_messages();
        assert!(events.any(|event| event.is_added(image)), "{frame}");
    }
}

fn change_the_letters(mut images: ResMut<Assets<Image>>, mut letters: ResMut<ImageOfTheLetters>) {
    letters.0 = images.add(Image::default());
}
