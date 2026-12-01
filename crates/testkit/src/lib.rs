use std::io::Write;

#[cfg(test)]
mod tests;

#[macro_export]
macro_rules! timing_assert {
    ($cond:expr $(,)?) => {
        $crate::timing_assert!($cond, "{}", stringify!($cond))
    };
    ($cond:expr, $($arg:tt)+) => {{
        let ok: bool = $cond;
        if !ok {
            $crate::timing_failed(file!(), line!(), &format!($($arg)+));
        }
        ok
    }};
}

pub fn timing_failed(file: &str, line: u32, message: &str) {
    let report = std::env::var_os("COROOM_TIMING_REPORT").map(std::path::PathBuf::from);
    let strict = std::env::var_os("COROOM_TIMING_STRICT").is_some_and(|value| value != "0");
    record(report.as_deref(), strict, file, line, message);
}

fn record(report: Option<&std::path::Path>, strict: bool, file: &str, line: u32, message: &str) {
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("?");
    let message = message.replace(['\n', '\r', '\t'], " ");
    eprintln!("timing warning at {file}:{line} ({test}): {message}");
    if let Some(path) = report {
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut report| {
                report.write_all(format!("{file}:{line}\t{test}\t{message}\n").as_bytes())
            });
        if let Err(error) = written {
            eprintln!("could not write the warning to {}: {error}", path.display());
        }
    }
    if strict {
        panic!("timing threshold exceeded at {file}:{line}: {message}");
    }
}
