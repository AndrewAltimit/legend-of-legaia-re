//! `cfg(gilrs)`: the `read` feature on a target gilrs reads controllers on.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(gilrs)");
    let android = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    if std::env::var_os("CARGO_FEATURE_READ").is_some() && !android {
        println!("cargo::rustc-cfg=gilrs");
    }
}
