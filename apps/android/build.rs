include!("../../crates/codec/build/ffmpeg_dirs.rs");

fn main() {
    println!("cargo:rerun-if-changed=../../crates/codec/build/ffmpeg_dirs.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        return;
    }
    if let Ok(dirs) = ffmpeg_dirs() {
        emit_rpath(&dirs.lib);
    }
}
