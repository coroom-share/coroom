use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use coroom_transport::download;

use super::{Asset, DownloadControl, UpdateError, network};

pub(super) enum Fetch {
    Finished,
    Paused(u64),
    RangeRefused,
}

pub(super) fn fetch(
    runtime: &tokio::runtime::Runtime,
    asset: &Asset,
    part_path: &Path,
    from: u64,
    headers: &[(&'static str, String)],
    control: &DownloadControl,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Fetch, UpdateError> {
    let total = asset.size;
    runtime.block_on(async {
        let woken = control.wake.notified();
        tokio::pin!(woken);
        woken.as_mut().enable();
        if control.is_paused() {
            return Ok(Fetch::Paused(from));
        }
        let mut response = tokio::select! {
            response = download::get(&asset.url, headers, from) => {
                response.map_err(|err| network(&err))?
            }
            () = &mut woken => return Ok(Fetch::Paused(from)),
        };
        let announced = match response.status.as_u16() {
            206 => response.range.and_then(|(_, total)| total),
            _ => response.content_length,
        };
        if total > 0 && announced.is_some_and(|announced| announced != total) {
            return Err(UpdateError::Damaged(format!(
                "{} does not have the size GitHub publishes; will retry later",
                asset.name
            )));
        }
        let mut done = match response.status.as_u16() {
            206 if response.range.is_some_and(|(start, _)| start == from) => from,
            200 => 0,
            206 | 416 => return Ok(Fetch::RangeRefused),
            status => {
                return Err(UpdateError::Network(format!(
                    "GitHub responded {status} to the download"
                )));
            }
        };
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(done > 0)
            .truncate(done == 0)
            .open(part_path)
            .map_err(|err| {
                UpdateError::Disk(format!("could not write {}: {err}", part_path.display()))
            })?;
        let step = (total / 1000).max(64 * 1024);
        let mut reported = done;
        progress(done, total);
        loop {
            let woken = control.wake.notified();
            tokio::pin!(woken);
            woken.as_mut().enable();
            if control.is_paused() {
                break;
            }
            let chunk = tokio::select! {
                chunk = response.chunk() => chunk.map_err(|err| network(&err))?,
                () = &mut woken => continue,
            };
            let Some(chunk) = chunk else {
                file.flush().map_err(|err| {
                    UpdateError::Disk(format!("could not write the download: {err}"))
                })?;
                progress(done, total);
                return Ok(Fetch::Finished);
            };
            if done + chunk.len() as u64 > total {
                return Err(UpdateError::Damaged(format!(
                    "{} arrived larger than GitHub says",
                    asset.name
                )));
            }
            file.write_all(&chunk)
                .map_err(|err| UpdateError::Disk(format!("could not write the download: {err}")))?;
            done += chunk.len() as u64;
            if done - reported >= step {
                reported = done;
                progress(done, total);
            }
        }
        file.flush()
            .map_err(|err| UpdateError::Disk(format!("could not write the download: {err}")))?;
        progress(done, total);
        Ok(Fetch::Paused(done))
    })
}
