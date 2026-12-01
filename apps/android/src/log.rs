use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, fmt};

pub const MAX_LOG_BYTES: u64 = 10 * 1024 * 1024;

pub const FILE_FILTER: &str = "warn,coroom=info";

pub fn log_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("logs")
}

pub fn log_path(data_dir: &Path) -> PathBuf {
    log_dir(data_dir).join("coroom.log")
}

fn previous_path(path: &Path) -> PathBuf {
    path.with_file_name("coroom.1.log")
}

pub fn files(data_dir: &Path) -> Vec<PathBuf> {
    let current = log_path(data_dir);
    let previous = previous_path(&current);
    [current, previous]
        .into_iter()
        .filter(|path| fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() > 0))
        .collect()
}

pub struct LogFile {
    path: PathBuf,
    state: Mutex<(File, u64)>,
    max: u64,
}

impl LogFile {
    pub fn create(path: &Path, max: u64) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let file = rotate(path)?;
        Ok(Self {
            path: path.to_owned(),
            state: Mutex::new((file, 0)),
            max,
        })
    }

    fn write_line(&self, buf: &[u8]) -> io::Result<usize> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.1 > 0
            && state.1 + buf.len() as u64 > self.max
            && let Ok(file) = rotate(&self.path)
        {
            *state = (file, 0);
        }
        state.0.write_all(buf)?;
        state.1 += buf.len() as u64;
        Ok(buf.len())
    }
}

fn rotate(path: &Path) -> io::Result<File> {
    if path.exists() {
        let previous = previous_path(path);
        let _ = fs::remove_file(&previous);
        let _ = fs::rename(path, &previous);
    }
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)
}

pub struct LogWriter<'a>(&'a LogFile);

impl Write for LogWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write_line(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .flush()
    }
}

impl<'a> MakeWriter<'a> for LogFile {
    type Writer = LogWriter<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        LogWriter(self)
    }
}

pub fn init(data_dir: &Path) -> Option<PathBuf> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let console = fmt::layer().with_ansi(false).without_time();
    #[cfg(target_os = "android")]
    let console = console.with_writer(logcat::Logcat);
    #[cfg(not(target_os = "android"))]
    let console = console.with_writer(io::stderr);
    let console = console.with_filter(filter);

    let path = log_path(data_dir);
    let (file, failed) = match LogFile::create(&path, MAX_LOG_BYTES) {
        Ok(file) => (Some(file), None),
        Err(err) => (None, Some(err)),
    };
    let opened = file.is_some();
    let file = file.map(|file| {
        fmt::layer()
            .with_writer(file)
            .with_ansi(false)
            .with_thread_names(true)
            .with_filter(EnvFilter::new(FILE_FILTER))
    });
    if tracing_subscriber::registry()
        .with(console)
        .with(file)
        .try_init()
        .is_err()
    {
        return None;
    }
    if let Some(err) = failed {
        tracing::warn!(path = %path.display(), error = %err, "could not open the log");
    }
    if !opened {
        return None;
    }
    log_panics();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "coroom starts"
    );
    Some(path)
}

fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        tracing::error!(thread = thread.name().unwrap_or("?"), "panic: {info}");
        previous(info);
    }));
}

#[cfg(target_os = "android")]
mod logcat;

#[cfg(test)]
mod tests;
