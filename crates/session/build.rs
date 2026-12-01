include!("../codec/build/ffmpeg_dirs.rs");

fn main() {
    println!("cargo:rerun-if-changed=../codec/build/ffmpeg_dirs.rs");
    if let Ok(dirs) = ffmpeg_dirs() {
        emit_rpath(&dirs.lib);
    }
}
