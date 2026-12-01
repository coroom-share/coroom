use std::path::{Path, PathBuf};

const MIN_LIBAVCODEC_MAJOR: u32 = 62;

#[allow(dead_code)]
struct FfmpegDirs {
    include: PathBuf,
    lib: PathBuf,
    libavcodec_major: u32,
}

#[allow(dead_code)]
fn ffmpeg_help(problem: &str) -> String {
    format!(
        "\n\ncoroom cannot be built with FFmpeg: {problem}.\n\n\
         coroom needs shared FFmpeg 8 (LGPL). To download the build pinned in\n\
         tools/ffmpeg.lock into third_party/ffmpeg/, run from the repository root:\n\n\
         \x20   tools/fetch-ffmpeg.sh          (Linux)\n\
         \x20   tools\\fetch-ffmpeg.ps1         (Windows, PowerShell)\n\n\
         To use another FFmpeg ≥ 8.0 build, export FFMPEG_INCLUDE_DIR (headers) and\n\
         FFMPEG_LIBS_DIR (libraries). More details in README.md, \"FFmpeg\".\n"
    )
}

fn env_path(name: &str) -> Option<PathBuf> {
    println!("cargo:rerun-if-env-changed={name}");
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn libavcodec_major(include: &Path) -> Result<u32, String> {
    let header = include.join("libavcodec").join("version_major.h");
    println!("cargo:rerun-if-changed={}", header.display());
    let text = std::fs::read_to_string(&header).map_err(|_| {
        format!(
            "no FFmpeg headers in {} (libavcodec/version_major.h is missing)",
            include.display()
        )
    })?;
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("#define LIBAVCODEC_VERSION_MAJOR"))
        .find_map(|value| value.trim().parse::<u32>().ok())
        .ok_or_else(|| format!("{} does not declare LIBAVCODEC_VERSION_MAJOR", header.display()))
}

fn has_libavcodec(lib: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(lib) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        name.starts_with("libavcodec.so")
            || name == "libavcodec.dylib"
            || name == "avcodec.lib"
            || name == "libavcodec.dll.a"
    })
}

fn ffmpeg_dirs() -> Result<FfmpegDirs, String> {
    let include = env_path("FFMPEG_INCLUDE_DIR")
        .ok_or_else(|| "FFMPEG_INCLUDE_DIR is not set (is .cargo/config.toml missing?)".to_owned())?;
    let lib = env_path("FFMPEG_LIBS_DIR")
        .ok_or_else(|| "FFMPEG_LIBS_DIR is not set (is .cargo/config.toml missing?)".to_owned())?;
    let libavcodec_major = libavcodec_major(&include)?;
    if libavcodec_major < MIN_LIBAVCODEC_MAJOR {
        return Err(format!(
            "the headers in {} are from libavcodec {libavcodec_major}, older than FFmpeg 8.0 \
             (libavcodec {MIN_LIBAVCODEC_MAJOR})",
            include.display()
        ));
    }
    println!("cargo:rerun-if-changed={}", lib.display());
    if !has_libavcodec(&lib) {
        return Err(format!("no FFmpeg libraries in {}", lib.display()));
    }
    let absolute = |path: PathBuf| std::fs::canonicalize(&path).unwrap_or(path);
    Ok(FfmpegDirs {
        include: absolute(include),
        lib: absolute(lib),
        libavcodec_major,
    })
}

fn emit_rpath(lib: &Path) {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let system = ["/usr", "/lib", "/lib64"].iter().any(|dir| lib.starts_with(dir));
    if target_os != "windows" && target_os != "macos" && !system {
        println!("cargo:rustc-link-arg=-Wl,--disable-new-dtags");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
    }
}
