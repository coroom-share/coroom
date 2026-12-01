use std::io::BufRead;
use std::time::{Duration, Instant};

use coroom_session::remote::RemoteSession;

#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub minute: f64,
    pub rss_bytes: u64,
    pub fds: usize,
    pub threads: usize,
    pub presented: [u64; 2],
}

fn page_size() -> u64 {
    let file = std::fs::File::open("/proc/self/smaps").expect("/proc/self/smaps");
    std::io::BufReader::new(file)
        .lines()
        .map_while(Result::ok)
        .find_map(|line| {
            let kb = line.strip_prefix("KernelPageSize:")?;
            kb.trim().trim_end_matches("kB").trim().parse::<u64>().ok()
        })
        .map_or(4096, |kb| kb * 1024)
}

fn rss_bytes(page_size: u64) -> u64 {
    let statm = std::fs::read_to_string("/proc/self/statm").expect("/proc/self/statm");
    let resident: u64 = statm
        .split_whitespace()
        .nth(1)
        .and_then(|pages| pages.parse().ok())
        .expect("resident pages");
    resident * page_size
}

fn open_fds() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("/proc/self/fd")
        .count()
}

fn threads() -> usize {
    std::fs::read_to_string("/proc/self/status")
        .expect("/proc/self/status")
        .lines()
        .find_map(|line| line.strip_prefix("Threads:"))
        .and_then(|count| count.trim().parse().ok())
        .expect("threads")
}

pub fn watch(
    host: &RemoteSession,
    guests: &[RemoteSession; 2],
    total: Duration,
    interval: Duration,
) -> Vec<Sample> {
    let page = page_size();
    let started = Instant::now();
    let mut samples: Vec<Sample> = Vec::new();
    println!("minute | memory (MiB) | descriptors | threads | presented");
    loop {
        let sample = Sample {
            minute: started.elapsed().as_secs_f64() / 60.0,
            rss_bytes: rss_bytes(page),
            fds: open_fds(),
            threads: threads(),
            presented: guests
                .each_ref()
                .map(|guest| guest.summary().frames_presented),
        };
        println!(
            "{:6.1} | {:12.1} | {:11} | {:7} | {} / {}",
            sample.minute,
            sample.rss_bytes as f64 / 1_048_576.0,
            sample.fds,
            sample.threads,
            sample.presented[0],
            sample.presented[1]
        );
        if let Some(previous) = samples.last() {
            for i in 0..2 {
                assert!(
                    sample.presented[i] > previous.presented[i],
                    "guest {i} stopped presenting at minute {:.1}",
                    sample.minute
                );
            }
        }
        assert!(
            !host.is_finished(),
            "the host finished: {:?}",
            host.end_reason()
        );
        samples.push(sample);
        if started.elapsed() >= total {
            return samples;
        }
        std::thread::sleep(interval.min(total.saturating_sub(started.elapsed())));
    }
}
