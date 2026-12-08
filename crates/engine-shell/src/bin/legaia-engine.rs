//! The `legaia-engine` program: [`legaia_engine_shell::app`] under this
//! process's command line.

#[cfg(feature = "bench-alloc")]
#[global_allocator]
static COUNTING_ALLOC: legaia_engine_render::profile::CountingAlloc =
    legaia_engine_render::profile::CountingAlloc;

fn main() -> anyhow::Result<()> {
    legaia_engine_shell::app::main()
}
