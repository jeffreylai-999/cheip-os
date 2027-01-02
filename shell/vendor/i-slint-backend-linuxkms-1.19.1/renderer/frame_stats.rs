// Cheip OS: the numbers of the frame rate overlay, for the renderers any
// phone can use (the MDP ones write their own)
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0

use std::time::Instant;

fn cpu_ms() -> f64 {
    let mut ts: nix::libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { nix::libc::clock_gettime(nix::libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    ts.tv_sec as f64 * 1000. + ts.tv_nsec as f64 / 1_000_000.
}

/// A frame being drawn, counted when it goes out of scope
pub struct Frame {
    renderer: &'static str,
    start: Instant,
    cpu: f64,
    rendered: std::cell::Cell<Option<(Instant, f64)>>,
}

// TEST ONLY (frame log): one line per frame in $XDG_RUNTIME_DIR/cheip-frame-log.txt
// wall clock ms, ms since the last frame start, render ms (cpu ms), present ms
fn real_ms() -> f64 {
    let mut ts: nix::libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { nix::libc::clock_gettime(nix::libc::CLOCK_REALTIME, &mut ts) };
    ts.tv_sec as f64 * 1000. + ts.tv_nsec as f64 / 1_000_000.
}
pub fn log_line(line: &str) {
    use std::io::Write;
    thread_local! {
        static LOG: std::cell::RefCell<(Option<std::io::BufWriter<std::fs::File>>, u32)> = const { std::cell::RefCell::new((None, 0)) };
    }
    LOG.with(|l| {
        let mut l = l.borrow_mut();
        if l.1 > 200_000 { return; }
        if l.0.is_none() {
            let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(|| "/tmp".into());
            l.0 = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("cheip-frame-log.txt")).ok().map(std::io::BufWriter::new);
        }
        l.1 += 1;
        let n = l.1;
        if let Some(w) = l.0.as_mut() {
            let _ = writeln!(w, "{:.1} {}", real_ms(), line);
            if n % 30 == 0 { let _ = w.flush(); }
        }
    });
}

impl Frame {
    pub fn start(renderer: &'static str) -> Self {
        Frame { renderer, start: Instant::now(), cpu: cpu_ms(), rendered: std::cell::Cell::new(None) }
    }
    /// TEST ONLY: the tree is drawn, presenting starts
    pub fn rendered(&self) {
        self.rendered.set(Some((Instant::now(), cpu_ms())));
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        thread_local! {
            /// Frames, their CPU time, the time between their starts (ms), the last start
            static SUM: std::cell::Cell<(u32, f64, f64, Option<Instant>)> = const { std::cell::Cell::new((0, 0., 0., None)) };
        }
        let (mut n, mut cpu, mut interval, last) = SUM.get();
        let since = last.map_or(f64::MAX, |l| (self.start - l).as_secs_f64() * 1000.);
        {
            let end = Instant::now();
            let (r_at, r_cpu) = self.rendered.get().unwrap_or((end, cpu_ms()));
            log_line(&format!("frame since {:.1} render {:.1} cpu {:.1} present {:.1}",
                if since == f64::MAX { -1. } else { since },
                (r_at - self.start).as_secs_f64() * 1000., r_cpu - self.cpu, (end - r_at).as_secs_f64() * 1000.));
        }
        // the first frame after a pause is left out: a pause is not frame time
        if since < 250. {
            (n, cpu, interval) = (n + 1, cpu + cpu_ms() - self.cpu, interval + since);
        }
        if n == 120 {
            let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(|| "/tmp".into());
            let line = format!("{} frames: cpu {:.1} ms, interval {:.1} ms\n", self.renderer, cpu / 120., interval / 120.);
            let _ = std::fs::write(dir.join("cheip-frames.txt"), line);
            (n, cpu, interval) = (0, 0., 0.);
        }
        SUM.set((n, cpu, interval, Some(self.start)));
    }
}
