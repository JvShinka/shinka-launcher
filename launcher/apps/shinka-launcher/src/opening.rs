//! The window that plays the opening: see-through, on its own thread and graphics device, over the
//! place where the launcher will be. The launcher loads and draws behind it, and takes over at the end.
use crate::{
    app::App,
    ui::{
        opening::{At, BURST, GATHER, Stage, Way},
        skin::Look,
    },
    window::{Below, Chain},
};
use anyhow::{Context, Result, ensure};
use larp_ui::{
    primitives::{FramePacket, OutputSpec},
    raster::Image,
    text::GlyphAtlas,
    theme::srgb_to_linear_f64,
};
use larp_ui_d3d12::{device::AdapterKind, renderer::Background};
use std::{
    path::Path,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

const CLASS: PCWSTR = w!("ShinkaLauncherOpening");
/// A launcher that is not ready by then is shown as it is.
const PATIENCE: Duration = Duration::from_secs(5);

/// How long the first frame waits for the launcher.
const HEAD_START: Duration = Duration::from_millis(80);

/// Where to play, in screen pixels.
#[derive(Clone, Copy)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f32,
}

/// The launcher as it looks now.
struct Page {
    packet: FramePacket,
    atlas: Arc<GlyphAtlas>,
    backdrop: Arc<Image>,
    revision: u64,
}

#[derive(Default)]
struct Shared {
    page: Mutex<Option<Arc<Page>>>,
    report: Mutex<String>,
    skip: AtomicBool,
    finished: AtomicBool,
    close: AtomicBool,
}

pub struct Opening {
    shared: Arc<Shared>,
    began: Instant,
}

impl Opening {
    pub fn start(main: HWND, place: Place, look: Look, way: Way, pace: f32) -> Self {
        let shared = Arc::new(Shared::default());
        let (ours, main) = (shared.clone(), main.0 as isize);
        let done = move |shared: &Shared| {
            shared.finished.store(true, Relaxed);
            unsafe {
                let _ = PostMessageW(Some(HWND(main as _)), WM_NULL, WPARAM(0), LPARAM(0));
            }
        };
        let play = move || {
            if let Err(e) = play(&ours, place, &look, way, pace, &done) {
                *ours.report.lock().unwrap_or_else(PoisonError::into_inner) = format!("Abertura não mostrada: {e:#}");
            }
            done(&ours);
        };
        if std::thread::Builder::new().name("opening".into()).spawn(play).is_err() {
            shared.finished.store(true, Relaxed);
        }
        Self { shared, began: Instant::now() }
    }

    /// Gives the opening the launcher's latest frame.
    pub fn publish(&self, app: &App) {
        let atlas = app.text().atlas();
        let mut page = self.shared.page.lock().unwrap_or_else(PoisonError::into_inner);
        let old = page.as_ref();
        let next = Page {
            packet: app.packet().clone(),
            atlas: old.filter(|p| p.atlas.revision() == atlas.revision()).map_or_else(|| Arc::new(atlas.clone()), |p| p.atlas.clone()),
            backdrop: old.filter(|p| p.revision == app.backdrop_rev).map_or_else(|| Arc::new(app.backdrop.clone()), |p| p.backdrop.clone()),
            revision: app.backdrop_rev,
        };
        *page = Some(Arc::new(next));
    }
    pub fn skip(&self) {
        self.shared.skip.store(true, Relaxed);
    }
    pub fn finished(&self) -> bool {
        self.shared.finished.load(Relaxed) || self.overdue()
    }
    pub fn overdue(&self) -> bool {
        self.began.elapsed() > PATIENCE
    }
    pub fn report(&self) -> String {
        self.shared.report.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}
impl Drop for Opening {
    fn drop(&mut self) {
        self.shared.close.store(true, Relaxed);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
}

pub(crate) struct Glass(pub HWND);
impl Glass {
    pub fn new(place: Place) -> Result<Self> {
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW {
                hInstance: instance,
                lpszClassName: CLASS,
                lpfnWndProc: Some(proc),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            });
            Ok(Self(CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("Shinka"),
                WS_POPUP,
                place.x,
                place.y,
                place.w as i32,
                place.h as i32,
                None,
                None,
                Some(instance),
                None,
            )?))
        }
    }
}
impl Drop for Glass {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

/// The opening ready to be drawn at any instant.
struct Player {
    chain: Chain,
    stage: Stage,
    sheet: Background,
    page: Option<(Arc<Page>, Background)>,
    packet: FramePacket,
    revision: u64,
    ink: [f32; 4],
}

impl Player {
    fn new(hwnd: HWND, place: Place, look: &Look, way: Way) -> Result<Self> {
        ensure!(place.w >= 640 && place.h >= 400, "janela pequena demais");
        let stage = Stage::new(place.w, place.h, place.scale, look, way);
        let (chain, sheet) = std::thread::scope(|s| {
            let sheet = s.spawn(|| stage.sheet(look));
            // Without a graphics card of its own the launcher simply appears.
            let chain = Chain::new(hwnd, OutputSpec::new(place.w, place.h, 1), AdapterKind::Hardware, true);
            (chain, sheet.join())
        });
        let (mut chain, sheet) = (chain?, sheet.ok().context("sem o cristal")?);
        let sheet = Background::upload(&mut chain.gpu, &sheet)?;
        let ink = stage.ink();
        let ink = [ink.r, ink.g, ink.b, 255].map(|v| srgb_to_linear_f64(f64::from(v) / 255.0) as f32);
        Ok(Self { chain, stage, sheet, page: None, packet: FramePacket::with_capacity(), revision: 0, ink })
    }

    /// Takes the launcher's latest frame, if it fits this window.
    fn take(&mut self, page: Arc<Page>) -> Result<bool> {
        let spec = page.packet.spec();
        if (spec.width, spec.height) != (self.stage.w, self.stage.h) {
            return Ok(false);
        }
        let texture = match self.page.take() {
            Some((old, texture)) if old.revision == page.revision => texture,
            _ => Background::upload(&mut self.chain.gpu, &page.backdrop)?,
        };
        self.page = Some((page, texture));
        Ok(true)
    }

    fn draw(&mut self, at: At, capture: bool) -> Result<Option<Image>> {
        self.revision += 1;
        let page = self.page.as_ref();
        self.stage.draw(&mut self.packet, self.revision, at, page.map(|(p, _)| &p.packet));
        let atlas = page.map(|(p, _)| &*p.atlas);
        if let Some(atlas) = atlas {
            self.packet.require_atlas(atlas);
        }
        let under = self.stage.under(at);
        let mut copies: Vec<_> = under.page.iter().filter_map(|a| page.map(|(_, t)| (t, *a, (a[0], a[1])))).collect();
        copies.extend(under.cell.map(|(a, to)| (&self.sheet, a, to)));
        self.chain.paint(&self.packet, atlas, Below::Parts { fill: (&under.ink, self.ink), copies }, capture)
    }
}

fn play(shared: &Shared, place: Place, look: &Look, way: Way, pace: f32, done: &dyn Fn(&Shared)) -> Result<()> {
    let born = Instant::now();
    let window = Glass::new(place)?;
    let mut player = Player::new(window.0, place, look, way)?;
    let ready = born.elapsed();
    let (mut start, mut burst) = (None::<Instant>, None::<Instant>);
    let mut marks: Vec<Instant> = Vec::with_capacity(512);
    let mut told = false;
    while !shared.close.load(Relaxed) && born.elapsed() < PATIENCE + Duration::from_secs(1) {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if matches!(msg.message, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                    shared.skip.store(true, Relaxed);
                }
                DispatchMessageW(&msg);
            }
        }
        let latest = shared.page.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(page) = latest
            && player.page.as_ref().is_none_or(|(old, _)| !Arc::ptr_eq(old, &page))
            && !player.take(page)?
        {
            break;
        }
        // The page is nearly always done by now. Sending it to the card first keeps every frame on time.
        if start.is_none() && player.page.is_none() && born.elapsed() < ready + HEAD_START {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        }
        player.chain.pace();
        let now = Instant::now();
        let since = (now - *start.get_or_insert(now)).as_secs_f32() * pace;
        if burst.is_none() && player.page.is_some() && since >= GATHER {
            burst = Some(now);
        }
        let mut t = burst.map(|b| (now - b).as_secs_f32() * pace);
        if player.page.is_some() && shared.skip.load(Relaxed) {
            t = Some(BURST);
        }
        player.draw(At { since, burst: t }, false)?;
        if marks.is_empty() {
            unsafe {
                let _ = ShowWindow(window.0, SW_SHOWNOACTIVATE);
            }
        }
        if !told {
            marks.push(Instant::now());
        }
        if t.is_some_and(|t| t >= BURST) && !told {
            told = true;
            *shared.report.lock().unwrap_or_else(PoisonError::into_inner) =
                format!("Abertura {}: pronta em {} ms, {}", way.title(), ready.as_millis(), rhythm(&marks));
            done(shared);
        }
    }
    Ok(())
}

/// Frames per second and the longest wait between two frames. The first ones settle the queue.
pub fn rhythm(marks: &[Instant]) -> String {
    let mut gaps: Vec<f32> = marks.windows(2).skip(3).map(|p| (p[1] - p[0]).as_secs_f32() * 1000.0).collect();
    if gaps.is_empty() {
        return "sem quadros".into();
    }
    let total: f32 = gaps.iter().sum();
    let late = gaps.iter().filter(|g| **g > 1.6 * total / gaps.len() as f32).count();
    let count = gaps.len();
    gaps.sort_by(f32::total_cmp);
    format!("{count} quadros a {:.0} por segundo, mediana {:.1} ms, 99% {:.1} ms, maior {:.1} ms, atrasados {late}", count as f32 * 1000.0 / total, gaps[count / 2], gaps[count * 99 / 100], gaps[count - 1])
}

/// Puts a see-through frame over a plain dark desktop.
pub(crate) fn desk(image: &mut Image) {
    for px in image.rgba.as_chunks_mut::<4>().0 {
        let rest = 1.0 - f32::from(px[3]) / 255.0;
        for (v, desk) in px.iter_mut().zip([34.0f32, 40.0, 48.0, 255.0]) {
            *v = (f32::from(*v) + desk * rest).min(255.0) as u8;
        }
    }
}

/// Saves real frames of every opening over a plain dark desktop, for looking at them.
pub fn shots(out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    let (w, h) = (1360u32, 850u32);
    let mut app = App::new(crate::core::prefs::state_dir()?, Arc::new(|| {}));
    app.system_motion(true);
    app.start();
    app.settle();
    let spec = OutputSpec::new(w, h, 1);
    app.frame(spec, 1.0);
    app.settle();
    app.frame(spec, 1.0);
    let place = Place { x: 0, y: 0, w, h, scale: 1.0 };
    for way in Way::ALL {
        let window = Glass::new(place)?;
        let mut player = Player::new(window.0, place, &app.prefs.look, way)?;
        let holder = Opening { shared: Arc::default(), began: Instant::now() };
        holder.publish(&app);
        let page = holder.shared.page.lock().unwrap_or_else(PoisonError::into_inner).clone();
        player.take(page.context("página")?)?;
        for (n, since) in [0.10f32, 0.20, 0.32, 0.40, 0.48, 0.56, 0.64, 0.74, 0.84, 0.92, 0.98, GATHER + BURST].into_iter().enumerate() {
            let at = At { since, burst: (since > GATHER).then_some(since - GATHER) };
            let mut image = player.draw(at, true)?.context("quadro")?;
            desk(&mut image);
            larp_ui::soft::write_png(&image, &out.join(format!("{}-{n:02}.png", way.title().to_lowercase())))?;
        }
    }
    crate::leap::shots(out, &app.prefs.look)
}
