//! The `legaia-engine` program: [`legaia_engine_shell::app`] under this
//! process's command line.

#[cfg(feature = "bench-alloc")]
#[global_allocator]
static COUNTING_ALLOC: legaia_engine_render::profile::CountingAlloc =
    legaia_engine_render::profile::CountingAlloc;

fn main() -> anyhow::Result<()> {
    legaia_app_theme::portable::keep_driver_caches();
    // The driver's compiled pipelines, kept across launches: the warm-up
    // builds them one at a time on some drivers (`engine-render`'s `pipes`).
    if let Some(dir) = legaia_engine_shell::launcher::pipeline_cache_dir() {
        legaia_engine_render::set_pipeline_cache_dir_unguarded(dir);
    }
    let ended = legaia_engine_shell::app::main();
    // A run that opened a window leaves as the window's own exits do: a
    // return from `main` would run the GPU driver's library destructors under
    // whatever its compiler threads are doing (`window::exit_process`).
    if legaia_engine_shell::platform::window_opened() {
        if let Err(e) = &ended {
            eprintln!("Error: {e:?}");
        }
        legaia_engine_shell::window::exit_process(i32::from(ended.is_err()));
    }
    ended
}
