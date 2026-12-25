pub mod app;
pub mod avatars;
pub mod events;
pub mod guest;
pub mod images;
pub mod jni;
mod log;
pub mod mouse;
pub mod readiness;
pub mod sentence;
pub mod store;
mod surface;
pub mod update;

use std::sync::{Arc, OnceLock};

static APP: OnceLock<Arc<app::App>> = OnceLock::new();

pub fn init(files_dir: &str, secret: &[u8], device: &str) -> Result<(), String> {
    if APP.get().is_some() {
        return Ok(());
    }
    log::init(std::path::Path::new(files_dir));
    let store = store::SealedStore::new(files_dir, secret)?;
    let _ = APP.set(Arc::new(app::App::new(store, device.to_owned())));
    Ok(())
}

pub fn app() -> Result<&'static Arc<app::App>, String> {
    APP.get()
        .ok_or_else(|| "the logic is not started (Native.init missing)".to_owned())
}
