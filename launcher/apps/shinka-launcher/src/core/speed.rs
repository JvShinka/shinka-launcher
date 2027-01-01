//! How fast the disk is being read and written during a preparation, by the launcher and by the tools it runs.
//! Windows already counts it for every program: looking at the counters costs nothing and measures no disk.
use larp_launcher::native_setup::tool_io;
use std::collections::VecDeque;

/// How many samples the graph keeps.
pub const KEPT: usize = 60;
/// Less than this in a second is only logs and small talk between programs.
const QUIET: f64 = 256.0 * 1024.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Io {
    pub read: u64,
    pub written: u64,
}

/// Everything read and written until now. It only grows while the launcher is open.
pub fn now() -> Io {
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessIoCounters, IO_COUNTERS};
    let mut own = IO_COUNTERS::default();
    let _ = unsafe { GetProcessIoCounters(GetCurrentProcess(), &mut own) };
    let (read, written) = tool_io();
    Io { read: read + own.ReadTransferCount, written: written + own.WriteTransferCount }
}

/// The measures of one preparation.
#[derive(Clone, Debug, Default)]
pub struct Speed {
    first: Option<Io>,
    last: Io,
    /// Bytes per second, read and written, the newest at the end.
    pub past: VecDeque<[f64; 2]>,
    pub free: Option<u64>,
}

impl Speed {
    pub fn add(&mut self, io: Io, seconds: f64, free: Option<u64>) {
        self.free = free;
        if self.first.is_some() && seconds > 0.0 {
            let rate = |now: u64, before: u64| now.saturating_sub(before) as f64 / seconds;
            if self.past.len() == KEPT {
                self.past.pop_front();
            }
            self.past.push_back([rate(io.read, self.last.read), rate(io.written, self.last.written)]);
        }
        self.first.get_or_insert(io);
        self.last = io;
    }

    /// Read and written per second: the average of the last moments, so the number can be read.
    pub fn rate(&self) -> [f64; 2] {
        let n = self.past.len().min(3);
        let sum = self.past.iter().rev().take(n).fold([0.0; 2], |s, p| [s[0] + p[0], s[1] + p[1]]);
        sum.map(|s| s / n.max(1) as f64)
    }

    pub fn peak(&self) -> f64 {
        self.past.iter().flatten().copied().fold(1.0, f64::max)
    }

    pub fn written(&self) -> u64 {
        self.first.map_or(0, |f| self.last.written.saturating_sub(f.written))
    }

    pub fn doing(&self) -> &'static str {
        match self.rate().map(|r| r > QUIET) {
            [true, true] => "Lendo e escrevendo no disco",
            [true, false] => "Lendo do disco",
            [false, true] => "Escrevendo no disco",
            [false, false] => "Processando, quase sem usar o disco",
        }
    }
}

/// "412 MB/s", "1,4 GB/s".
pub fn words(rate: f64) -> String {
    let mb = rate / 1_048_576.0;
    if mb >= 1000.0 {
        format!("{:.1} GB/s", mb / 1024.0).replace('.', ",")
    } else if mb >= 10.0 || mb < 0.05 {
        format!("{mb:.0} MB/s")
    } else {
        format!("{mb:.1} MB/s").replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_tells_reading_from_writing_and_how_much_was_written() {
        let mut s = Speed::default();
        // What happened before the preparation is not counted.
        s.add(Io { read: 5 << 30, written: 7 << 30 }, 0.5, None);
        assert_eq!((s.written(), s.rate(), s.past.len()), (0, [0.0; 2], 0));
        s.add(Io { read: (5 << 30) + (100 << 20), written: 7 << 30 }, 0.5, None);
        assert_eq!((s.doing(), words(s.rate()[0]).as_str()), ("Lendo do disco", "200 MB/s"));
        for i in 1..=100u64 {
            s.add(Io { read: (5 << 30) + (100 << 20), written: (7 << 30) + i * (1 << 30) }, 0.5, Some(9));
        }
        assert_eq!((s.doing(), words(s.rate()[1]).as_str(), s.written()), ("Escrevendo no disco", "2,0 GB/s", 100 << 30));
        assert_eq!((s.past.len(), s.free), (KEPT, Some(9)));
        assert_eq!((words(0.0), words(1_572_864.0)), ("0 MB/s".into(), "1,5 MB/s".into()));
    }

    #[test]
    fn what_this_program_writes_is_counted() {
        let (d, before) = (tempfile::tempdir().unwrap(), now());
        std::fs::write(d.path().join("a"), vec![1; 3 << 20]).unwrap();
        assert!(now().written >= before.written + (3 << 20));
    }
}
