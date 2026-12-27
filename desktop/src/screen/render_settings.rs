//! How Bevy uses the graphics card and the threads. Its own settings are for a large game: this window has a few hundred
//! small pictures and stays open for the whole day beside the agents, which need the memory more.
//!
//! The numbers behind each choice are in the CLAUDE.md of this folder.

use bevy::app::{PluginGroupBuilder, TaskPoolOptions, TaskPoolPlugin};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{MemoryHints, RenderCreation, WgpuFeatures, WgpuSettings};

pub(super) fn light_on_memory(plugins: PluginGroupBuilder) -> PluginGroupBuilder {
    plugins
        .set(RenderPlugin {
            render_creation: RenderCreation::Automatic(Box::new(graphics())),
            ..default()
        })
        .set(TaskPoolPlugin {
            task_pool_options: one_thread_for_each_kind_of_work(),
        })
}

fn graphics() -> WgpuSettings {
    WgpuSettings {
        // The other choice reserves blocks of 128 MB before there is anything to put in them.
        memory_hints: MemoryHints::MemoryUsage,
        // By default Bevy turns on all that the card has, such as ray tracing, and the driver loads what each one needs.
        // The limits stay the ones of the card, so this never asks an old one for more than before.
        disabled_features: Some(WgpuFeatures::all()),
        ..default()
    }
}

/// A frame has little to divide: waking another thread costs more than what it would do. Each of the three kinds of work
/// of Bevy keeps one, so the limit is lower than what they have together. What waits, such as an agent, never uses them.
fn one_thread_for_each_kind_of_work() -> TaskPoolOptions {
    TaskPoolOptions {
        max_total_threads: 1,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use bevy::render::settings::WgpuSettingsPriority;

    use super::*;

    #[test]
    fn the_graphics_card_reserves_little_memory() {
        assert!(matches!(graphics().memory_hints, MemoryHints::MemoryUsage));
    }

    #[test]
    fn a_card_with_everything_is_asked_for_nothing_that_the_window_does_not_use() {
        let settings = graphics();
        let disabled = settings
            .disabled_features
            .unwrap_or_else(WgpuFeatures::empty);
        // The same sum that Bevy does with what the card has.
        let asked = (WgpuFeatures::all() - disabled) | settings.features;
        assert_eq!(
            asked,
            WgpuFeatures::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
        );
    }

    /// The other two choices ask for fixed limits, and the program closes at the start on a card below them.
    #[test]
    fn an_old_card_is_asked_only_for_the_limits_that_it_has() {
        let settings = graphics();
        assert!(matches!(
            settings.priority,
            WgpuSettingsPriority::Functionality
        ));
        assert!(settings.constrained_limits.is_none());
    }

    #[test]
    fn a_large_computer_does_not_get_a_thread_for_each_processor() {
        let threads = one_thread_for_each_kind_of_work();
        let most = threads.max_total_threads;
        for kind in [threads.io, threads.async_compute, threads.compute] {
            assert_eq!((kind.min_threads, most), (1, 1));
        }
    }
}
