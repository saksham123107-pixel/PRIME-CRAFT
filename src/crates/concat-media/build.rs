//! What FFmpeg's static archives need from a phone.
//!
//! On the desktop FFmpeg arrives as shared libraries that carry their own
//! dependencies. A phone links the archives that
//! `scripts/ffmpeg-mobile.sh` builds, and an archive brings nothing with
//! it: the platform libraries its code calls into - zlib, the hardware
//! codec bridges, and on Android the JNI shim - have to be named here.
//! The list is the `Libs:` line of the pkg-config files that build writes.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    match os.as_str() {
        // MediaCodec through the NDK and the JNI shim it rides on. libatomic
        // backs the lock-free counters FFmpeg uses on AArch64. Not camera2ndk:
        // the only FFmpeg code that needs it is the android_camera input, which
        // scripts/ffmpeg-mobile.sh configures out, and the library exists only
        // from API 24 -- linking it would put an API 24 dependency in an APK
        // that must load on API 23.
        "android" => {
            for lib in ["z", "m", "atomic", "android", "mediandk"] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        // VideoToolbox and AudioToolbox, the hardware codecs, the
        // frameworks they hand buffers through, and Security for the TLS
        // behind https.
        "ios" => {
            for lib in ["z", "m"] {
                println!("cargo:rustc-link-lib={lib}");
            }
            for framework in [
                "VideoToolbox",
                "AudioToolbox",
                "CoreMedia",
                "CoreVideo",
                "CoreFoundation",
                "Foundation",
                "Security",
            ] {
                println!("cargo:rustc-link-lib=framework={framework}");
            }
        }
        _ => {}
    }
}
