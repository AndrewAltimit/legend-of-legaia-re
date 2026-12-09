//! Names the release target this build's archive is published under
//! (`scripts/ci/release-build.sh`'s matrix): both macOS slices ship in one
//! universal archive, the Windows build is the GNU one, and the Android
//! build is the arm64 APK.

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let archive = if target.ends_with("-apple-darwin") {
        "universal-apple-darwin".to_string()
    } else if target.contains("-windows-") {
        "x86_64-pc-windows-gnu".to_string()
    } else if target.contains("-android") {
        // The APK (`scripts/android/build-apk.sh`), named for its ABI.
        "android-arm64".to_string()
    } else {
        target
    };
    println!("cargo:rustc-env=LEGAIA_UPDATER_TARGET={archive}");
    println!("cargo:rerun-if-changed=build.rs");
}
