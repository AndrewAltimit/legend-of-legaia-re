//! The Windows executables (`legaia-engine.exe`, and `legaia-launch.exe`,
//! shipped as `Legend of Legaia.exe`) carry the game icon
//! (`legaia_app_theme::win_icon`); other targets build nothing here.
//!
//! The engine's main thread runs the window's event loop, whose scene load
//! needs more than 1 MiB of stack: the default an MSVC link reserves on
//! Windows (mingw's is 2 MiB, Linux and macOS give the main thread 8 MiB). A
//! Windows link reserves the 8 MiB the other desktops give it.
//!
//! `legaia-engine.exe` exports the two words a laptop's NVIDIA or AMD driver
//! reads to give a program the fast graphics card (the statics are in the
//! binary's own source). An executable exports nothing unless told to.
//!
//! `cfg(gilrs)`: the `gamepad` feature on a target gilrs reads controllers
//! on. Android's controllers come through `platform` instead.

fn main() {
    legaia_app_theme::win_icon::embed_in_bins(legaia_app_theme::icons::GAME_ICO);
    main_thread_stack();
    fast_gpu_exports();
    println!("cargo::rustc-check-cfg=cfg(gilrs)");
    let android = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    if std::env::var_os("CARGO_FEATURE_GAMEPAD").is_some() && !android {
        println!("cargo::rustc-cfg=gilrs");
    }
}

/// The main thread's stack reserve on a Windows link, in bytes.
const MAIN_STACK: u32 = 8 << 20;

fn main_thread_stack() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let arg = match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => format!("/STACK:{MAIN_STACK}"),
        _ => format!("-Wl,--stack,{MAIN_STACK}"),
    };
    println!("cargo::rustc-link-arg-bin=legaia-engine={arg}");
}

/// The names the graphics drivers look up in an executable's export table.
const FAST_GPU_WORDS: [&str; 2] = [
    "NvOptimusEnablement",
    "AmdPowerXpressRequestHighPerformance",
];

fn fast_gpu_exports() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for word in FAST_GPU_WORDS {
            println!("cargo::rustc-link-arg-bin=legaia-engine=/EXPORT:{word},DATA");
        }
        return;
    }
    // GNU ld takes an executable's exports from a module definition file.
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let def = std::path::Path::new(&out).join("fast_gpu.def");
    let words = FAST_GPU_WORDS.map(|w| format!("    {w} DATA\n")).concat();
    std::fs::write(&def, format!("EXPORTS\n{words}")).expect("write the export list");
    println!("cargo::rustc-link-arg-bin=legaia-engine={}", def.display());
}
