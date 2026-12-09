# shellcheck shell=bash
# The Android tools the build scripts use, by the paths setup-android-sdk.sh
# lays out under $ANDROID_HOME. Sourced, not run.
#
# On an x86_64 host the SDK's build tools run as they are. On an aarch64 host
# (the self-hosted runner) Google ships no build tools; the x86_64 ones run
# under qemu-x86_64 with a private glibc that setup-android-sdk.sh unpacks, and
# the NDK's sysroot is used with the host's own clang.

: "${ANDROID_HOME:?set ANDROID_HOME (scripts/android/setup-android-sdk.sh prints it)}"
export ANDROID_HOME
BUILD_TOOLS="$ANDROID_HOME/build-tools/36.0.0"
ANDROID_JAR="$ANDROID_HOME/platforms/android-36/android.jar"
NDK="$ANDROID_HOME/ndk/29.0.14206865"
NDK_LLVM="$NDK/toolchains/llvm/prebuilt/linux-x86_64"
X86_ROOT="$ANDROID_HOME/x86_64-glibc"

if [[ "$(uname -m)" == x86_64 ]]; then
    aapt2() { "$BUILD_TOOLS/aapt2" "$@"; }
    zipalign() { "$BUILD_TOOLS/zipalign" "$@"; }
    CLANG="$NDK_LLVM/bin/clang"
    LLVM_STRIP="$NDK_LLVM/bin/llvm-strip"
else
    _x86() {
        local tool="$1"
        shift
        qemu-x86_64-static "$X86_ROOT/usr/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2" \
            --library-path "$X86_ROOT/usr/lib/x86_64-linux-gnu:$BUILD_TOOLS/lib64" "$BUILD_TOOLS/$tool" "$@"
    }
    aapt2() { _x86 aapt2 "$@"; }
    zipalign() { _x86 zipalign "$@"; }
    CLANG="$(command -v clang)"
    LLVM_STRIP="$(command -v llvm-strip || command -v llvm-strip-18)"
fi

# A clang that links for Android against the NDK's sysroot and runtime.
_wrapper="$ANDROID_HOME/bin/aarch64-linux-android-clang"
if [[ ! -x "$_wrapper" ]]; then
    mkdir -p "$ANDROID_HOME/bin"
    cat >"$_wrapper" <<EOF
#!/bin/sh
exec "$CLANG" --target=aarch64-linux-android29 --sysroot="$NDK_LLVM/sysroot" \\
    -resource-dir "$NDK_LLVM/lib/clang/21" --rtlib=compiler-rt --unwindlib=libunwind \\
    -L"$NDK_LLVM/lib/clang/21/lib/linux/aarch64" -fuse-ld=lld \\
    -Wno-unused-command-line-argument "\$@"
EOF
    chmod +x "$_wrapper"
fi
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$_wrapper"
export CC_aarch64_linux_android="$_wrapper"
export AR_aarch64_linux_android="$(command -v llvm-ar || command -v llvm-ar-18)"
