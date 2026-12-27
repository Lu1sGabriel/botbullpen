//! How Bevy uses the graphics card and the threads. Its own settings are for a large game: this window has a few hundred
//! small pictures and stays open for the whole day beside the agents, which need the memory more.
//!
//! The numbers behind each choice are in the CLAUDE.md of this folder.

use bevy::app::{PluginGroupBuilder, TaskPoolOptions, TaskPoolPlugin};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{MemoryHints, RenderCreation, WgpuFeatures, WgpuSettings};

/// wgpu takes nothing smaller.
const SMALLEST_BLOCK: u64 = 4 * 1024 * 1024;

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
        memory_hints: small_blocks_of_memory(),
        // By default Bevy turns on all that the card has, such as ray tracing, and the driver loads what each one needs.
        // The limits stay the ones of the card, so this never asks an old one for more than before.
        disabled_features: Some(WgpuFeatures::all()),
        ..default()
    }
}

/// The blocks in which the card gives its memory. In `MemoryUsage`, the choice of wgpu for little memory, each new block has
/// twice the size of the one before, up to 64 MB: coming back from minimized reserved a whole one for a texture of 8 MB.
/// Here they never grow. What is larger than a block, as a texture of the whole window, has one of its own size, which goes
/// away with it.
fn small_blocks_of_memory() -> MemoryHints {
    MemoryHints::Manual {
        suballocated_device_memory_block_size: SMALLEST_BLOCK..SMALLEST_BLOCK,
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

    /// The first size is the one of the first block, and the last one is how far they grow.
    #[test]
    fn the_graphics_card_reserves_small_blocks_that_never_grow() {
        let MemoryHints::Manual {
            suballocated_device_memory_block_size: sizes,
        } = graphics().memory_hints
        else {
            panic!("the blocks of wgpu grow up to 64 MB");
        };
        assert_eq!(sizes, SMALLEST_BLOCK..SMALLEST_BLOCK);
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
