//! The performance laboratory. It reads the log the engine already writes, after the match, so a match
//! costs nothing more. Counters of Windows can be added once a second, only when the user turns that on.
use super::tech::{Session, field};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, Write},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Below this the scene is a menu, a loading screen or the opening.
const CITY: u32 = 3_000;
/// Scenes are only compared with scenes that ask for about the same work.
const BAND: u32 = 1_000;
/// Two matches of the same build differ by this much by chance, measured on this PC.
pub const NOISE_MS: f32 = 2.7;
/// Readings of about 5 seconds that a band needs in both matches.
const ENOUGH: u32 = 3;
const KEEP: usize = 200;

/// The engine's own summary of about 5 seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    /// Seconds since 1970, UTC.
    pub at: f64,
    pub fps: f32,
    pub ms: f32,
    pub draws: u32,
    pub median: f32,
    pub p95: f32,
    pub p99: f32,
    pub longest: f32,
    /// Pipelines still being made, and draws dropped for lack of one.
    pub making: u32,
    pub dropped: u32,
}

impl Reading {
    /// The game holds some scenes at exactly 30.
    pub fn held(&self) -> bool {
        (29.9..=30.1).contains(&self.fps) && (33.2..=33.5).contains(&self.median)
    }
    pub fn free(&self) -> bool {
        self.draws >= CITY && !self.held()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    pub at: f64,
    pub cpu: f32,
    pub core: f32,
    pub gpu: f32,
    pub vram_mib: f32,
    pub ram_free_mib: f32,
}

/// One match, as read from its log.
#[derive(Clone, Debug, Default)]
pub struct Match {
    pub began: String,
    pub first: f64,
    pub last: f64,
    pub readings: Vec<Reading>,
    pub vram_peak: u32,
    pub vram_budget: u32,
    pub shared_peak: u32,
    pub budget_cuts: u32,
    pub evicted: u32,
    pub remade_soon: u32,
    pub pipeline_wait_ms: f32,
    pub lacking: u32,
    pub sound_gaps: u32,
    pub samples: Vec<Sample>,
    pub sampling_us: u32,
    pub tech: Session,
}

/// "2026-12-29T19:23:22.653576Z" as seconds since 1970.
fn instant(text: &str) -> Option<f64> {
    let t = text.as_bytes();
    if t.len() < 20 || t[10] != b'T' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (y, shift) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let day = (153 * shift + 2) / 5 + d - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + day - 719_468;
    let rest: f64 = text.get(17..)?.trim_end_matches('Z').parse().ok()?;
    Some((days * 86_400 + n(11..13)? * 3_600 + n(14..16)? * 60) as f64 + rest)
}

/// The number right after `mark`.
fn after(line: &str, mark: &str) -> Option<f32> {
    let rest = line.split_once(mark)?.1.trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    rest[..end].trim_end_matches('.').parse().ok()
}
/// The number right before `mark`.
fn before(line: &str, mark: &str) -> Option<f32> {
    line.split_once(mark)?.0.rsplit([' ', '(']).next()?.parse().ok()
}
fn json(line: &str, key: &str) -> Option<f32> {
    after(line, &format!("\"{key}\":"))
}

impl Match {
    fn line(&mut self, line: &str, times: &mut Reading) {
        if line.contains(" fps, ") && line.contains(" draws/frame") {
            let Some(at) = instant(line.split(' ').next().unwrap_or_default()) else { return };
            let (Some(fps), Some(draws)) = (before(line, " fps, "), before(line, " draws/frame")) else { return };
            self.readings.push(Reading {
                at,
                fps,
                ms: before(line, " ms/frame").unwrap_or_default(),
                draws: draws as u32,
                making: before(line, " being made)").unwrap_or_default() as u32,
                dropped: before(line, " without a host pipeline").unwrap_or_default() as u32,
                ..std::mem::take(times)
            });
        } else if line.contains("times between presents over") {
            *times = Reading {
                median: after(line, ", median ").unwrap_or_default(),
                p95: after(line, "95th percentile ").unwrap_or_default(),
                p99: after(line, ", 99th ").unwrap_or_default(),
                longest: after(line, ", longest ").unwrap_or_default(),
                ..Default::default()
            };
        } else if line.contains("card memory, the system's count") {
            let peak = |now: u32, v: Option<f32>| now.max(v.unwrap_or_default() as u32);
            self.vram_peak = peak(self.vram_peak, after(line, "card's own in use "));
            self.shared_peak = peak(self.shared_peak, after(line, "shared with the card in use "));
            if let Some(b) = after(line, "MB of a budget of ") {
                self.vram_budget = if self.vram_budget == 0 { b as u32 } else { self.vram_budget.min(b as u32) };
            }
        } else if line.contains("the system changed its budget from ") {
            let (from, to) = (after(line, "budget from "), after(line, " MB to "));
            self.budget_cuts += u32::from(matches!((from, to), (Some(a), Some(b)) if b < a));
        } else if line.contains("vram trim: tier") {
            self.evicted += after(line, "evicted: textures ").unwrap_or_default() as u32;
            self.remade_soon = line.split_once("[total ").and_then(|(_, r)| before(r, " soon")).unwrap_or_default() as u32;
        } else if line.contains("driving telemetry") {
            self.pipeline_wait_ms = json(line, "pso_wait_ms_sum").unwrap_or_default();
            self.lacking = json(line, "tex_lacking").unwrap_or_default() as u32 + json(line, "tex_not_made").unwrap_or_default() as u32;
        } else if line.contains("audio diagnostics") {
            let n = |k| field(line, k).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            self.sound_gaps += n("mixer_gaps") + n("spatial_gaps");
        } else {
            self.tech.line(line);
        }
    }

    pub fn read(path: &Path) -> Self {
        let mut out = Self::default();
        let Ok(file) = fs::File::open(path) else { return out };
        out.tech.found = true;
        let mut times = Reading::default();
        let (mut last, mut first) = (0.0, None);
        for line in std::io::BufReader::with_capacity(1 << 20, file).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            if first.is_none()
                && let Some(at) = line.split(' ').next().and_then(instant)
            {
                first = Some(at);
            }
            out.line(&line, &mut times);
        }
        if let Some(r) = out.readings.last() {
            last = r.at;
        }
        out.first = first.unwrap_or_default();
        out.last = last.max(out.first);
        out.began = local(out.first);
        out
    }

    pub fn free(&self) -> impl Iterator<Item = &Reading> {
        self.readings.iter().filter(|r| r.free())
    }
}

/// Seconds since 1970 as this PC writes the time.
pub fn local(at: f64) -> String {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    if at <= 0.0 {
        return String::new();
    }
    let ticks = ((at + 11_644_473_600.0) * 1e7) as u64;
    let file = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut t) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&file, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut t).is_err() {
            return String::new();
        }
    }
    format!("{:02}/{:02}/{} às {:02}:{:02}", t.wDay, t.wMonth, t.wYear, t.wHour, t.wMinute)
}

pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

// ---------------------------------------------------------------- summary

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Band {
    pub readings: u32,
    /// Sum of milliseconds per frame, one per reading.
    pub ms_sum: f32,
}

/// What is kept of a match. Small, and without any name or path.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Summary {
    /// Start of the match in seconds, which tells matches apart.
    pub id: u64,
    pub began: String,
    pub minutes: f32,
    /// What the match ran with: the build and the graphics choices.
    pub setup: String,
    pub free: u32,
    pub held: u32,
    pub fps: f32,
    pub low: f32,
    pub high: f32,
    pub p95: f32,
    /// 0 in matches kept before this was read.
    pub p99: f32,
    pub longest: f32,
    /// Frames shown for each one rendered. 1 without frame generation.
    pub shown: f32,
    pub vram_peak: u32,
    pub vram_budget: u32,
    pub bands: BTreeMap<u32, Band>,
}

fn average(values: impl Iterator<Item = f32>) -> Option<f32> {
    let (n, sum) = values.fold((0u32, 0.0), |(n, s), v| (n + 1, s + v));
    (n > 0).then(|| sum / n as f32)
}

pub fn summary(m: &Match, setup: &str) -> Summary {
    let mut out = Summary {
        id: m.first as u64,
        began: m.began.clone(),
        minutes: ((m.last - m.first) / 60.0) as f32,
        setup: setup.into(),
        held: m.readings.iter().filter(|r| r.held()).count() as u32,
        vram_peak: m.vram_peak,
        vram_budget: m.vram_budget,
        shown: m.tech.generation.values().filter(|g| g.working > 0).map(|g| g.most).max().unwrap_or(1) as f32,
        ..Default::default()
    };
    // Frames over time, not an average of averages.
    out.fps = average(m.free().map(|r| r.ms)).map_or(0.0, |ms| 1_000.0 / ms.max(0.1));
    for r in m.free() {
        out.low = if out.free == 0 { r.fps } else { out.low.min(r.fps) };
        out.high = out.high.max(r.fps);
        out.longest = out.longest.max(r.longest);
        out.free += 1;
        let b = out.bands.entry(r.draws / BAND * BAND).or_default();
        b.readings += 1;
        b.ms_sum += r.ms;
    }
    out.p95 = average(m.free().map(|r| r.p95)).unwrap_or_default();
    out.p99 = average(m.free().map(|r| r.p99)).unwrap_or_default();
    out
}

/// Several matches of the same settings as one, so chance weighs less.
pub fn pooled(all: &[Summary]) -> Summary {
    let mut out = Summary::default();
    for s in all {
        out.free += s.free;
        for (band, b) in &s.bands {
            let sum = out.bands.entry(*band).or_default();
            sum.readings += b.readings;
            sum.ms_sum += b.ms_sum;
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub enum Compared {
    /// Not enough of the same kind of scene in both.
    Little,
    /// Milliseconds per frame, new minus old: negative is faster.
    Same { ms: f32, readings: u32 },
    Faster { ms: f32, readings: u32 },
    Slower { ms: f32, readings: u32 },
}

/// Compares scenes that ask for the same work. Averages of whole matches say nothing: the places differ.
pub fn compare(old: &Summary, new: &Summary) -> Compared {
    let (mut weight, mut sum) = (0u32, 0.0);
    for (band, a) in &old.bands {
        let Some(b) = new.bands.get(band).filter(|b| b.readings.min(a.readings) >= ENOUGH) else { continue };
        let n = a.readings.min(b.readings);
        weight += n;
        sum += (b.ms_sum / b.readings as f32 - a.ms_sum / a.readings as f32) * n as f32;
    }
    // One minute of comparable scenes.
    if weight < 12 {
        return Compared::Little;
    }
    let (ms, readings) = (sum / weight as f32, weight);
    if ms.abs() <= NOISE_MS {
        Compared::Same { ms, readings }
    } else if ms < 0.0 {
        Compared::Faster { ms, readings }
    } else {
        Compared::Slower { ms, readings }
    }
}

// ---------------------------------------------------------------- history

const HISTORY: &str = "desempenho.jsonl";

/// The matches kept, the oldest first. A damaged line is skipped.
pub fn history(state: &Path) -> Vec<Summary> {
    fs::read_to_string(state.join(HISTORY)).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// Adds a match, or replaces it when it was already there.
pub fn remember(state: &Path, new: &Summary) -> Result<Vec<Summary>> {
    let mut all = history(state);
    if new.free == 0 || new.id == 0 {
        return Ok(all);
    }
    match all.iter_mut().find(|s| s.id == new.id) {
        // Read again later, the settings of today must not replace those of that day.
        Some(old) => *old = Summary { setup: old.setup.clone(), ..new.clone() },
        None => all.push(new.clone()),
    }
    all.drain(..all.len().saturating_sub(KEEP));
    fs::create_dir_all(state)?;
    let temp = state.join("desempenho.jsonl.tmp");
    let mut file = fs::File::create(&temp)?;
    for s in &all {
        writeln!(file, "{}", serde_json::to_string(s)?)?;
    }
    drop(file);
    fs::rename(temp, state.join(HISTORY))?;
    Ok(all)
}

// ---------------------------------------------------------------- diagnosis

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sure {
    High,
    Medium,
    Low,
}

impl Sure {
    pub fn title(self) -> &'static str {
        match self {
            Self::High => "Confiança alta",
            Self::Medium => "Confiança média",
            Self::Low => "Confiança baixa",
        }
    }
}

/// What a finding points to. `Waiting` is time lost between processor and card, with neither at its top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Limit {
    Gpu,
    Cpu,
    Waiting,
    Vram,
    Ram,
    Streaming,
    Shaders,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub limit: Option<Limit>,
    pub title: String,
    pub evidence: String,
    pub sure: Sure,
    pub trouble: bool,
}

fn pt(v: f32, digits: usize) -> String {
    format!("{v:.digits$}").replace('.', ",")
}

/// How much two series move together, from -1 to 1.
fn together(pairs: &[(f32, f32)]) -> f32 {
    let n = pairs.len() as f32;
    let (mx, my) = (pairs.iter().map(|p| p.0).sum::<f32>() / n, pairs.iter().map(|p| p.1).sum::<f32>() / n);
    let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        xy += (x - mx) * (y - my);
        xx += (x - mx).powi(2);
        yy += (y - my).powi(2);
    }
    if xx * yy > 0.0 { xy / (xx * yy).sqrt() } else { 0.0 }
}

const GPU_LIMIT: &str = "A placa de vídeo é o limite";
const CPU_LIMIT: &str = "O processador é o limite";
const CPU_HINT: &str = "Indício de limite no processador";
const WAITING: &str = "Nenhum dos dois está no máximo";
const NO_LIMIT: &str = "Limite não identificado só pelo registro";
const VRAM_FULL: &str = "A memória de vídeo chegou ao limite";
const VRAM_TIGHT: &str = "A memória de vídeo ficou apertada";
const RAM_TIGHT: &str = "A memória RAM ficou apertada";
const LATE: &str = "Texturas não chegaram a tempo";
const MAKING: &str = "Shaders sendo preparados durante o jogo";
const WAITED: &str = "O jogo esperou por shaders";

fn limit(title: &str) -> Option<Limit> {
    Some(match title {
        GPU_LIMIT => Limit::Gpu,
        CPU_LIMIT | CPU_HINT => Limit::Cpu,
        WAITING => Limit::Waiting,
        NO_LIMIT => Limit::Unknown,
        VRAM_FULL | VRAM_TIGHT => Limit::Vram,
        RAM_TIGHT => Limit::Ram,
        LATE => Limit::Streaming,
        MAKING | WAITED => Limit::Shaders,
        _ => return None,
    })
}

/// What held the match back, each with its evidence. Never a guess without numbers.
pub fn diagnose(m: &Match) -> Vec<Finding> {
    let free: Vec<&Reading> = m.free().collect();
    let mut out = Vec::new();
    let mut put = |title: &str, evidence: String, sure, trouble| out.push(Finding { limit: limit(title), title: title.into(), evidence, sure, trouble });
    if free.len() < 6 {
        put("Partida curta demais para um diagnóstico", format!("Só {} leituras de jogo livre. Jogue ao menos um minuto andando pela cidade.", free.len()), Sure::High, false);
        return out;
    }
    let span = format!("{} de jogo livre", minutes(free.len()));

    // Seconds in which the engine was in the open city, for the counters of Windows.
    let city: Vec<&Sample> = m.samples.iter().filter(|s| free.iter().any(|r| s.at <= r.at && s.at > r.at - 5.5)).collect();
    if city.len() >= 20 {
        let mean = |f: fn(&Sample) -> f32| average(city.iter().map(|s| f(s))).unwrap_or_default();
        let (gpu, core, cpu) = (mean(|s| s.gpu), mean(|s| s.core), mean(|s| s.cpu));
        let numbers = format!("Em {} segundos medidos: placa em {}%, núcleo mais ocupado em {}%, processador inteiro em {}%.", city.len(), pt(gpu, 0), pt(core, 0), pt(cpu, 0));
        if gpu >= 93.0 {
            put(GPU_LIMIT, numbers, Sure::High, true);
        } else if core >= 85.0 || cpu >= 85.0 {
            put(CPU_LIMIT, numbers, Sure::High, true);
        } else {
            put(WAITING, format!("{numbers} O tempo se perde em esperas entre um e outro, ou no disco."), Sure::Medium, true);
        }
    } else {
        let pairs: Vec<(f32, f32)> = free.iter().map(|r| (r.draws as f32, r.ms)).collect();
        let r = together(&pairs);
        let numbers = format!("Em {span}, o tempo de cada quadro acompanha a quantidade de objetos na tela com força {} de 1.", pt(r.max(0.0), 2));
        if r >= 0.6 && free.len() >= 12 {
            put(CPU_HINT, format!("{numbers} Objetos custam mais ao processador. Ligue a medição detalhada para confirmar."), Sure::Medium, true);
        } else {
            put(NO_LIMIT, format!("{numbers} Isso não basta para apontar processador ou placa. Ligue a medição detalhada."), Sure::Low, false);
        }
    }

    if city.len() >= 20 {
        let least = city.iter().map(|s| s.ram_free_mib).fold(f32::MAX, f32::min);
        if least < 1_500.0 {
            put(RAM_TIGHT, format!("Só {} MB livres no pior momento. O Windows passa a usar o disco no lugar dela.", pt(least, 0)), Sure::High, true);
        }
    }

    if m.vram_budget > 0 {
        let share = m.vram_peak as f32 / m.vram_budget as f32 * 100.0;
        let numbers = format!("Pico de {} MB, com {} MB liberados pelo Windows ({}%). {} texturas foram retiradas.", m.vram_peak, m.vram_budget, pt(share, 0), m.evicted);
        if share >= 97.0 {
            put(VRAM_FULL, numbers, Sure::High, true);
        } else if share >= 90.0 || m.evicted > 200 {
            put(VRAM_TIGHT, numbers, Sure::Medium, true);
        } else {
            put("A memória de vídeo sobrou", numbers, Sure::High, false);
        }
        if m.budget_cuts > 0 {
            put("O Windows reduziu a memória de vídeo do jogo", format!("{} na partida. Costuma ser outro programa usando a placa.", if m.budget_cuts == 1 { "Uma vez".into() } else { format!("{} vezes", m.budget_cuts) }), Sure::High, share >= 85.0);
        }
    }
    if m.lacking > 0 {
        put(LATE, format!("{} pedidos sem textura pronta na partida.", m.lacking), Sure::High, true);
    }
    let making: Vec<&&Reading> = free.iter().filter(|r| r.making > 0 || r.dropped > 0).collect();
    if !making.is_empty() {
        put(MAKING, format!("Em {} de {} leituras. Diminui nas próximas partidas, porque ficam guardados.", making.len(), free.len()), Sure::High, making.len() * 4 > free.len());
    }
    if m.pipeline_wait_ms > 1_000.0 {
        put(WAITED, format!("{} segundos no total da partida, contando o carregamento.", pt(m.pipeline_wait_ms / 1_000.0, 1)), Sure::Medium, true);
    }
    let stops: Vec<&&Reading> = free.iter().filter(|r| r.longest >= 100.0).collect();
    if let Some(worst) = stops.iter().max_by(|a, b| a.longest.total_cmp(&b.longest)) {
        put("Travadas curtas", format!("Quadros de mais de 100 ms em {} de {} leituras. A maior foi de {} ms, aos {} da partida.", stops.len(), free.len(), pt(worst.longest, 0), clock(worst.at - m.first)), Sure::High, true);
    }
    if m.sound_gaps > 0 {
        put("O som falhou", format!("{} interrupções registradas pelo motor.", m.sound_gaps), Sure::High, true);
    }
    let held = m.readings.iter().filter(|r| r.held()).count();
    if held > 0 {
        put("Cenas travadas em 30 pelo próprio jogo", format!("{}, na abertura e em cenas prontas. Ficam fora da média.", minutes(held)), Sure::High, false);
    }
    out.sort_by_key(|f| !f.trouble);
    out
}

/// Readings are about 5 seconds apart.
fn minutes(readings: usize) -> String {
    let s = readings * 5;
    if s < 90 { format!("{s} segundos") } else { format!("{} minutos", pt(s as f32 / 60.0, 1)) }
}
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

// ---------------------------------------------------------------- counters of Windows

/// Reads the counters of Windows until it is stopped. One reading a second, never more.
pub struct Sampler {
    stop: Arc<AtomicBool>,
    data: Arc<Mutex<(Vec<Sample>, u64)>>,
}

impl Sampler {
    pub fn start() -> Self {
        let out = Self { stop: Arc::default(), data: Arc::default() };
        let (stop, data) = (out.stop.clone(), out.data.clone());
        std::thread::spawn(move || {
            let Some(meter) = Meter::new() else { return };
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(1));
                let began = Instant::now();
                let sample = meter.read();
                let spent = began.elapsed().as_micros() as u64;
                let Ok(mut d) = data.lock() else { return };
                // Four hours is plenty.
                if d.0.len() < 14_400 {
                    d.0.push(sample);
                    d.1 += spent;
                }
            }
        });
        out
    }

    /// The samples, and how long one took on average, in microseconds.
    pub fn finish(self) -> (Vec<Sample>, u32) {
        self.stop.store(true, Ordering::Relaxed);
        let Ok(mut d) = self.data.lock() else { return Default::default() };
        let cost = d.1 / d.0.len().max(1) as u64;
        (std::mem::take(&mut d.0), cost as u32)
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

use windows::Win32::System::Performance::{PDH_HCOUNTER, PDH_HQUERY};

struct Meter {
    query: PDH_HQUERY,
    cpu: PDH_HCOUNTER,
    gpu: PDH_HCOUNTER,
    vram: PDH_HCOUNTER,
}

impl Meter {
    fn new() -> Option<Self> {
        use windows::{Win32::System::Performance::*, core::w};
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut m = Self { query, cpu: Default::default(), gpu: Default::default(), vram: Default::default() };
            PdhAddEnglishCounterW(query, w!("\\Processor(*)\\% Processor Time"), 0, &mut m.cpu);
            PdhAddEnglishCounterW(query, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut m.gpu);
            PdhAddEnglishCounterW(query, w!("\\GPU Adapter Memory(*)\\Dedicated Usage"), 0, &mut m.vram);
            // Shares need two readings.
            PdhCollectQueryData(query);
            Some(m)
        }
    }

    fn values(&self, counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
        use windows::Win32::System::Performance::*;
        unsafe {
            let (mut bytes, mut count) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None);
            if bytes == 0 {
                return Vec::new();
            }
            let mut buffer = vec![0u64; bytes as usize / 8 + 1];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items)) != 0 {
                return Vec::new();
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.FmtValue.CStatus <= 1)
                .map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue))
                .collect()
        }
    }

    fn read(&self) -> Sample {
        unsafe { windows::Win32::System::Performance::PdhCollectQueryData(self.query) };
        let mut out = Sample { at: now(), ram_free_mib: super::memory::available_mib().unwrap_or_default() as f32, ..Default::default() };
        for (name, v) in self.values(self.cpu) {
            if name == "_Total" {
                out.cpu = v as f32;
            } else {
                out.core = out.core.max(v as f32);
            }
        }
        // Each program has its own share of the same engine.
        out.gpu = self.values(self.gpu).iter().map(|(_, v)| *v as f32).sum::<f32>().min(100.0);
        out.vram_mib = self.values(self.vram).iter().map(|(_, v)| (*v / 1_048_576.0) as f32).fold(0.0, f32::max);
        out
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        unsafe { windows::Win32::System::Performance::PdhCloseQuery(self.query) };
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Two lines the engine really writes for each reading.
    fn pair(second: u32, fps: f32, draws: u32, median: f32, longest: f32) -> String {
        let t = format!("2026-12-29T19:{:02}:{:02}.500000Z", second / 60, second % 60);
        format!(
            "{t}  INFO larp_gpu::host: times between presents over 170 frames: shortest 24.4 ms, median {median}, 95th percentile 33.4, 99th 50.7, longest {longest}; change from one to the next: median 2.2 ms, 95th percentile 7.4, largest 23.6\n\
             {t}  INFO larp_gpu::host: {fps} fps, {:.1} ms/frame (5.3 ms preparing: copies 0.1 ms 0.2 MB; 0.0 ms on the GPU; 0.1 ms copying back 0.0 MB), {draws} draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 2 indirect executions; the card's busy share unknown (no card clock)\n",
            1_000.0 / fps
        )
    }

    /// Reads this computer: run by hand with --ignored --nocapture. `SHINKA_METER_SECONDS` keeps it reading
    /// during a whole match, to compare the frame rate with and without it.
    #[test]
    #[ignore]
    fn measure_the_meter() {
        let seconds = std::env::var("SHINKA_METER_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
        let sampler = Sampler::start();
        std::thread::sleep(Duration::from_secs(seconds));
        let (samples, us) = sampler.finish();
        println!("MEDIDA {} leituras, {us} us cada, ultima {:?}", samples.len(), samples.last());
        assert!(!samples.is_empty());
    }

    /// A whole log: the opening, held scenes and two minutes in the city.
    pub fn log(faster_ms: f32) -> String {
        let mut out = String::from("2026-12-29T19:00:00.000000Z  INFO larp_gpu::host: host device: selected high-performance adapter adapter=NVIDIA GeForce RTX 5070 vendor=0x10de vram_mb=11943\n");
        out += &pair(5, 30.0, 11, 33.3, 40.0);
        out += &pair(10, 30.0, 6_000, 33.3, 40.0);
        for i in 0..24 {
            let draws = 5_000 + i % 3 * 1_000;
            let ms = 20.0 + draws as f32 / 600.0 - faster_ms;
            out += &pair(15 + i * 5, 1_000.0 / ms, draws, 29.5, if i == 7 { 180.0 } else { 54.1 });
        }
        out += "2026-12-29T19:03:00.0Z  INFO larp_gpu::host:   card memory, the system's count: the card's own in use 10400 MB of a budget of 10656 MB, the PC's shared with the card in use 737 MB of 15571 MB\n";
        out += "2026-12-29T19:03:00.1Z  INFO larp_gpu::host: card memory: the system changed its budget from 11175 MB to 10478 MB (frame 3372); at the last look 7753 MB of the card's\n";
        out += "2026-12-29T19:03:00.2Z  INFO larp_gpu::driving: driving telemetry {\"tex_made\":119814,\"tex_not_made\":0,\"pso_wait_ms_sum\":323.5,\"tex_lacking\":0}\n";
        out += "2026-12-29T19:03:00.3Z  INFO larp_gpu::slfg: fg_state backend=streamline req_mult=2 eff_mult=2 presented_per_real=2.00 status=ok vram_est_mib=84\n";
        out + "linha cortada no meio 2026-12-2"
    }

    fn read(text: &str) -> Match {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("play.log.err");
        fs::write(&p, text).unwrap();
        Match::read(&p)
    }

    #[test]
    fn the_time_of_the_log_is_read_right() {
        assert_eq!(instant("1970-01-01T00:00:00.000000Z"), Some(0.0));
        assert_eq!(instant("2026-12-29T19:23:22.5Z"), Some(1_798_572_202.5));
        assert_eq!(instant("2024-02-29T00:00:00.0Z"), Some(1_709_164_800.0));
        for bad in ["", "abc", "2026-12-29 19:23:22.5", "açúcar é bom demais, não é?"] {
            assert_eq!(instant(bad), None);
        }
    }

    #[test]
    fn a_log_becomes_a_match_and_held_scenes_stay_out() {
        let m = read(&log(0.0));
        assert_eq!((m.readings.len(), m.free().count()), (26, 24));
        assert_eq!((m.vram_peak, m.vram_budget, m.shared_peak, m.budget_cuts), (10_400, 10_656, 737, 1));
        assert_eq!((m.readings[2].median, m.readings[2].p95, m.readings[2].p99), (29.5, 33.4, 50.7));
        assert_eq!(m.tech.adapter.as_deref(), Some("NVIDIA GeForce RTX 5070"));
        let s = summary(&m, "x");
        assert_eq!((s.free, s.held, s.bands.len(), s.shown), (24, 2, 3, 2.0));
        assert!((s.fps - 33.3).abs() < 0.5, "{}", s.fps);
        assert!(s.low <= s.fps && s.fps <= s.high);
    }

    #[test]
    fn only_equal_scenes_are_compared_and_chance_is_not_a_gain() {
        let base = summary(&read(&log(0.0)), "");
        assert!(matches!(compare(&base, &summary(&read(&log(1.5)), "")), Compared::Same { .. }));
        assert!(matches!(compare(&base, &summary(&read(&log(5.0)), "")), Compared::Faster { ms, readings: 24 } if (ms + 5.0).abs() < 0.2));
        assert!(matches!(compare(&base, &summary(&read(&log(-5.0)), "")), Compared::Slower { .. }));
        // Another part of the city: more frames there prove nothing.
        let mut other = base.clone();
        other.bands = base.bands.iter().map(|(k, v)| (k + 20_000, v.clone())).collect();
        assert_eq!(compare(&base, &other), Compared::Little);
    }

    #[test]
    fn the_diagnosis_shows_its_evidence_and_admits_what_it_does_not_know() {
        let mut m = read(&log(0.0));
        let find = |m: &Match, t: &str| diagnose(m).into_iter().find(|f| f.title.contains(t));
        assert_eq!(find(&m, "Indício de limite no processador").unwrap().sure, Sure::Medium);
        assert!(find(&m, "memória de vídeo chegou ao limite").unwrap().evidence.contains("10400"));
        assert!(find(&m, "Travadas curtas").unwrap().evidence.contains("180"));
        assert!(find(&m, "travadas em 30").is_some());
        let sample = |gpu, core| m.free().flat_map(|r| [r.at - 1.0, r.at - 2.0]).map(|at| Sample { at, gpu, core, cpu: 60.0, ..Default::default() }).collect::<Vec<_>>();
        let (card, cpu, none) = (sample(98.0, 70.0), sample(70.0, 97.0), sample(70.0, 60.0));
        m.samples = card;
        assert_eq!(find(&m, "placa de vídeo é o limite").unwrap().sure, Sure::High);
        m.samples = cpu;
        assert_eq!(find(&m, "O processador é o limite").unwrap().sure, Sure::High);
        m.samples = none;
        assert!(find(&m, "Nenhum dos dois").is_some());
        let short = Match { readings: m.readings[..4].to_vec(), ..Default::default() };
        assert!(diagnose(&short)[0].title.contains("curta demais"));
        assert!(diagnose(&read("")).len() == 1);
    }

    #[test]
    fn the_history_keeps_each_match_once() {
        let d = tempfile::tempdir().unwrap();
        let s = summary(&read(&log(0.0)), "ultra");
        assert_eq!(remember(d.path(), &s).unwrap().len(), 1);
        let again = remember(d.path(), &Summary { setup: "outro".into(), ..s.clone() }).unwrap();
        assert_eq!((again.len(), again[0].setup.as_str()), (1, "ultra"));
        fs::write(d.path().join(HISTORY), format!("quebrada\n{}\n", serde_json::to_string(&s).unwrap())).unwrap();
        for i in 1..=KEEP as u64 + 5 {
            remember(d.path(), &Summary { id: i, ..s.clone() }).unwrap();
        }
        assert_eq!(history(d.path()).len(), KEEP);
        assert_eq!(remember(d.path(), &Summary::default()).unwrap().len(), KEEP);
    }

    #[test]
    fn the_counters_of_windows_answer_and_cost_little() {
        let Some(m) = Meter::new() else { return };
        std::thread::sleep(Duration::from_millis(300));
        let began = Instant::now();
        let s = m.read();
        assert!(began.elapsed() < Duration::from_secs(2));
        assert!((0.0..=100.5).contains(&s.cpu) && s.ram_free_mib > 0.0, "{s:?}");
    }
}
