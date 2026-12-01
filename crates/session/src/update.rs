use std::time::{Duration, SystemTime, UNIX_EPOCH};

use coroom_transport::ServerTrust;
use coroom_transport::api::ApiClient;

mod download;
mod error;
pub mod machine;
mod protocol;
mod release;
mod version;

pub use download::{DownloadControl, Downloaded, download, part_name, sha256_file, verify_sha256};
pub use error::UpdateError;
pub use machine::{
    Channel, Command, Failure, HomeNotice, NoticeOnly, Progress, Stage, Updater, Wait,
};
pub use protocol::{ProtocolGap, is_protocol_rejection, protocol_gap, protocol_gap_with};
pub use release::{Asset, Package, Release, newer_than, parse_digest};
pub use version::Version;

pub const REPOSITORY: &str = "coroom-share/coroom";

pub const API_URL: &str = "https://api.github.com";

pub const RELEASES_PAGE: &str = "https://github.com/coroom-share/coroom/releases";

pub const DOWNLOADS: &str = "https://github.com/coroom-share/coroom/releases/download/";

const TIMEOUT: Duration = Duration::from_secs(20);

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub fn due(last_check: Option<u64>, now: u64, interval_hours: u32) -> bool {
    match last_check {
        None => true,
        Some(last) => last > now || now - last >= u64::from(interval_hours.max(1)) * 3600,
    }
}

pub fn check(current: &str) -> Result<Option<Release>, UpdateError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| UpdateError::Other(format!("could not set up the network: {err}")))?;
    runtime.block_on(async {
        let trust =
            ServerTrust::system_roots().map_err(|err| UpdateError::Other(err.to_string()))?;
        let client = ApiClient::new(API_URL, trust)
            .and_then(|client| {
                client
                    .tcp_only()
                    .with_header("user-agent", &user_agent(current))
            })
            .and_then(|client| client.with_header("accept", "application/vnd.github+json"))
            .map_err(|err| UpdateError::Other(err.to_string()))?;
        let path = format!("/repos/{REPOSITORY}/releases/latest");
        let response = tokio::time::timeout(TIMEOUT, client.get(&path))
            .await
            .map_err(|_| UpdateError::Network("GitHub did not respond in time".to_owned()))?
            .map_err(|err| UpdateError::Network(format!("could not query GitHub: {err}")))?;
        match response.status.as_u16() {
            200 => newer_than(current, &response.body).map_err(UpdateError::Other),
            404 => Ok(None),
            403 | 429 => Err(UpdateError::Network(
                "GitHub is rate-limiting requests from this network; will retry later".to_owned(),
            )),
            status => Err(UpdateError::Network(format!("GitHub responded {status}"))),
        }
    })
}

pub fn user_agent(current: &str) -> String {
    format!("coroom/{current}")
}
