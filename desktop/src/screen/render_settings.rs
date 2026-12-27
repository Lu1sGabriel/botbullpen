//! How Bevy uses the graphics card and the threads. Its own settings are for a large game: this window has a few hundred
//! small pictures and stays open for the whole day beside the agents, which need the memory more.
//!
//! The numbers behind each choice are in the CLAUDE.md of this folder.

use bevy::app::{PluginGroupBuilder, TaskPoolOptions, TaskPoolPlugin};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{MemoryHints, RenderCreation, WgpuSettings};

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
    use super::*;

    #[test]
    fn the_graphics_card_reserves_little_memory() {
        assert!(matches!(graphics().memory_hints, MemoryHints::MemoryUsage));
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
