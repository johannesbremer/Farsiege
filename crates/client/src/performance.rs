//! Opt-in, local measurements. Use real time so a stalled frame isn't
//! shortened by the simulation's catch-up limit.
use crate::locale::Texts;
use rift_arena::{ShotKind, State};
use std::{collections::VecDeque, time::Duration};

#[derive(Default)]
pub struct Performance {
    pub lines: [String; 3],
    elapsed: Duration,
    frames: u32,
    worst: Duration,
    sent: VecDeque<(u32, Duration)>,
    last_snapshot: Option<Duration>,
    ack_delay: Option<Duration>,
}

impl Performance {
    pub fn sent(&mut self, seq: u32, now: Duration) {
        if self.sent.len() == 128 {
            self.sent.pop_front();
        }
        self.sent.push_back((seq, now));
    }

    pub fn received(&mut self, ack: u32, now: Duration) {
        self.last_snapshot = Some(now);
        // Only measure the exact command echoed by the server. Multiple
        // controls may have been coalesced into a single snapshot.
        while let Some(&(seq, at)) = self.sent.front() {
            if ack.wrapping_sub(seq) > i32::MAX as u32 {
                break;
            }
            self.sent.pop_front();
            if seq == ack {
                self.ack_delay = Some(now.saturating_sub(at));
            }
        }
    }

    pub fn frame(&mut self, dt: Duration, now: Duration, state: &State, online: bool, lang: &Texts) {
        self.elapsed += dt;
        self.frames += 1;
        self.worst = self.worst.max(dt);
        if self.elapsed < Duration::from_secs(1) {
            return;
        }
        let fps = self.frames as f64 / self.elapsed.as_secs_f64();
        let arrows = state.shots.iter().filter(|s| s.kind == ShotKind::Embedded).count();
        let memory = memory_mib().map_or_else(|| "-".into(), |m| format!("{m} MiB"));
        self.lines[0] = format!(
            "{fps:.0} FPS   {} ms   max {} ms",
            lang.decimal((1000. / fps) as f32),
            self.worst.as_millis()
        );
        self.lines[1] = format!("{memory}   /   {} {arrows}", lang.perf_arrows());
        if online {
            let ms = |v: Option<Duration>| v.map_or_else(|| "-".into(), |t| format!("{} ms", t.as_millis()));
            let age = self.last_snapshot.map(|t| now.saturating_sub(t));
            self.lines[2] =
                format!("ACK {}   /   {} {}", ms(self.ack_delay.take()), lang.perf_age(), ms(age));
        }
        bevy::log::info!(
            "{} tick {} | {} | {} | {}",
            state.arena.label(),
            state.tick,
            self.lines[0],
            self.lines[1],
            self.lines[2]
        );
        self.elapsed = Duration::ZERO;
        self.frames = 0;
        self.worst = Duration::ZERO;
    }
}

// Native resident memory, or the size of the game's linear memory on web.
#[cfg(target_arch = "wasm32")]
fn memory_mib() -> Option<u64> {
    Some(core::arch::wasm32::memory_size::<0>() as u64 / 16)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn memory_mib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let rss = status.lines().find_map(|line| line.strip_prefix("VmRSS:"))?;
    Some(rss.split_whitespace().next()?.parse::<u64>().ok()? / 1024)
}

#[cfg(target_vendor = "apple")]
fn memory_mib() -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::mach_task_basic_info>::uninit();
    let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
    // SAFETY: Mach writes into its matching struct with the specified word count.
    #[allow(deprecated)]
    unsafe {
        let result = libc::task_info(
            libc::mach_task_self(),
            libc::MACH_TASK_BASIC_INFO,
            info.as_mut_ptr().cast(),
            &mut count,
        );
        if result != libc::KERN_SUCCESS || count != libc::MACH_TASK_BASIC_INFO_COUNT {
            return None;
        }
        Some(info.assume_init().resident_size / 1048576)
    }
}

#[cfg(target_os = "windows")]
fn memory_mib() -> Option<u64> {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut counters = PROCESS_MEMORY_COUNTERS::default();
    // SAFETY: the pseudo-handle is valid for this process and the buffer is the given size.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters,
            size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
    };
    (ok != 0).then_some(counters.WorkingSetSize as u64 / 1048576)
}

#[cfg(not(any(
    target_arch = "wasm32",
    target_os = "linux",
    target_os = "android",
    target_vendor = "apple",
    target_os = "windows"
)))]
fn memory_mib() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rift_arena::Game;

    #[test]
    fn stalls_are_uncapped_and_samples_expire() {
        let state = Game::new().state;
        let lang = Texts::new("en");
        let mut p = Performance::default();
        let ms = Duration::from_millis;
        p.sent(7, ms(100));
        p.sent(8, ms(125));
        p.received(8, ms(200));
        assert!(p.sent.is_empty());
        p.frame(ms(250), ms(250), &state, true, &lang);
        assert!(p.lines[0].is_empty());
        p.frame(ms(750), ms(1000), &state, true, &lang);
        assert_eq!(p.lines[0], "2 FPS   500.0 ms   max 750 ms");
        assert_eq!(p.lines[2], "ACK 75 ms   /   Snapshot age 800 ms");
        for i in 1..=50 {
            p.frame(ms(20), ms(1000 + i * 20), &state, true, &lang);
        }
        assert_eq!(p.lines[0], "50 FPS   20.0 ms   max 20 ms");
        assert_eq!(p.lines[2], "ACK -   /   Snapshot age 1800 ms");
    }

    #[test]
    fn lost_acks_do_not_grow_history_or_poison_later_samples() {
        let mut p = Performance::default();
        for seq in 0..500 {
            p.sent(seq, Duration::ZERO);
        }
        assert_eq!(p.sent.len(), 128);
        p.received(1, Duration::from_secs(1));
        assert!(p.ack_delay.is_none());
        p.received(499, Duration::from_secs(1));
        assert_eq!(p.ack_delay, Some(Duration::from_secs(1)));
        assert!(p.sent.is_empty());
    }
}
