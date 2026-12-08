//! The Windows executables (`legaia-engine.exe`, and `legaia-launch.exe`,
//! shipped as `Legend of Legaia.exe`) carry the game icon
//! (`legaia_app_theme::win_icon`); other targets build nothing here.
//!
//! `cfg(gilrs)`: the `gamepad` feature on a target gilrs reads controllers
//! on. Android's controllers come through `platform` instead.

fn main() {
    legaia_app_theme::win_icon::embed_in_bins(legaia_app_theme::icons::GAME_ICO);
    println!("cargo::rustc-check-cfg=cfg(gilrs)");
    let android = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    if std::env::var_os("CARGO_FEATURE_GAMEPAD").is_some() && !android {
        println!("cargo::rustc-cfg=gilrs");
    }
}
