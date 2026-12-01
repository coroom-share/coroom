include!("../../crates/codec/build/ffmpeg_dirs.rs");

fn main() {
    println!("cargo:rerun-if-changed=../../crates/codec/build/ffmpeg_dirs.rs");
    println!("cargo:rerun-if-changed=../../packaging/icons/coroom.ico");
    if let Ok(dirs) = ffmpeg_dirs() {
        emit_rpath(&dirs.lib);
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("../../packaging/icons/coroom.ico")
            .set("ProductName", "Coroom")
            .set("FileDescription", "Coroom");
        if let Err(err) = resource.compile() {
            println!("cargo:warning=could not embed the Windows icon: {err}");
            std::process::exit(1);
        }
    }
}
