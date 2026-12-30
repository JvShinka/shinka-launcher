//! "Iniciar" leaps to the whole screen and stays until the game's own window is there. The window is
//! see-through, never takes the focus from the game, and a click sends it away.
use crate::{
    opening::{Glass, Place, desk},
    ui::{
        canvas::{Canvas, Motion, Pointer},
        icons,
        skin::{self, Look},
        theme::{BODY, ON_COLOR, SOFT, TEXT},
    },
    window::{Below, Chain},
};
use anyhow::{Context, Result};
use larp_ui::{
    primitives::{FramePacket, OutputSpec, Rect, SLOT_MIDDLE, Shape},
    raster::Image,
    text::TextSystem,
};
use larp_ui_d3d12::device::AdapterKind;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PWSTR},
};

/// The leap itself, and leaving, in seconds.
const RISE: f32 = 0.62;
const LEAVE: f32 = 0.40;
/// A game that is not there by then does not keep the screen covered.
const PATIENCE: f32 = 12.0;

#[derive(Default)]
struct Shared {
    covered: AtomicBool,
    ended: AtomicBool,
    /// The match ended, or somebody clicked.
    leave: AtomicBool,
}

pub struct Leap(Arc<Shared>);

impl Leap {
    /// `from`: the button, in pixels of the monitor at `place`.
    pub fn start(place: Place, from: Rect, look: Look) -> Self {
        let shared = Arc::new(Shared::default());
        let ours = shared.clone();
        let play = move || {
            // Without a graphics card of its own there is no leap, and the game opens the same.
            let _ = play(&ours, place, from, &look);
            ours.covered.store(true, Relaxed);
            ours.ended.store(true, Relaxed);
        };
        if std::thread::Builder::new().name("leap".into()).spawn(play).is_err() {
            shared.covered.store(true, Relaxed);
            shared.ended.store(true, Relaxed);
        }
        Self(shared)
    }
    /// Nothing under it can be seen now.
    pub fn covered(&self) -> bool {
        self.0.covered.load(Relaxed)
    }
    pub fn ended(&self) -> bool {
        self.0.ended.load(Relaxed)
    }
    pub fn leave(&self) {
        self.0.leave.store(true, Relaxed);
    }
}
impl Drop for Leap {
    fn drop(&mut self) {
        self.leave();
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) * 0.5 }
}

struct Player {
    chain: Chain,
    place: Place,
    from: Rect,
    look: Look,
    packet: FramePacket,
    text: TextSystem,
    motion: Motion,
    revision: u64,
}

impl Player {
    fn new(hwnd: HWND, place: Place, from: Rect, look: &Look) -> Result<Self> {
        let mut text = TextSystem::new();
        text.set_scale(place.scale);
        Ok(Self {
            chain: Chain::new(hwnd, OutputSpec::new(place.w, place.h, 1), AdapterKind::Hardware, true)?,
            place,
            from,
            look: *look,
            packet: FramePacket::with_capacity(),
            text,
            motion: Motion::new(true),
            revision: 0,
        })
    }

    /// `t`: since the click. `gone`: how much of the leaving has passed, from 0 to 1.
    fn draw(&mut self, t: f32, gone: f32, capture: bool) -> Result<Option<Image>> {
        skin::wear(&self.look);
        self.revision += 1;
        let s = self.place.scale;
        self.packet.reset(OutputSpec::new(self.place.w, self.place.h, 1), self.revision);
        let _ = self.packet.begin_slot(SLOT_MIDDLE);
        let (mut targets, pointer) = (Vec::new(), Pointer::default());
        let mut canvas = Canvas::new(&mut self.packet, &mut self.text, &mut targets, &mut self.motion, &pointer, s);
        let f = Rect::new(self.from.x / s, self.from.y / s, self.from.w / s, self.from.h / s);
        canvas.floating(1.0 - ease(gone), 0.0, false, |c| scene(c, f, t));
        self.packet.finish();
        self.packet.require_atlas(self.text.atlas());
        self.chain.paint(&self.packet, Some(self.text.atlas()), Below::Parts { fill: (&[], [0.0; 4]), copies: Vec::new() }, capture)
    }
}

fn scene(c: &mut Canvas, from: Rect, t: f32) {
    let k = ease(t / RISE);
    // First it swells a little, like something about to jump.
    let swell = 10.0 * (t / 0.16).clamp(0.0, 1.0) * (1.0 - k);
    let mix = |a: f32, b: f32| a + (b - a) * k;
    let r = Rect::new(mix(from.x - swell, -8.0), mix(from.y - swell, -8.0), mix(from.w + swell * 2.0, c.w + 16.0), mix(from.h + swell * 2.0, c.h + 16.0));
    let radius = skin::r_card() * (1.0 - k);
    let dark = ease((t - RISE * 0.55) / 0.5);
    if k < 1.0 {
        c.glow(r, skin::accent().alpha(0.45 * (1.0 - k)), 60.0, radius);
    }
    let edge = skin::accent().mix_srgb(skin::ink(), 0.2 + 0.8 * dark);
    let heart = skin::accent().mix_srgb(skin::bright(), 0.6).mix_srgb(skin::panel(), dark);
    c.gradient(r, [edge, heart, edge], 100.0, radius);

    // The arrow of the button grows with it and passes the viewer.
    let size = mix(18.0, c.h * 0.5);
    let shade = 1.0 - ease(t / (RISE * 0.95));
    if shade > 0.01 {
        let (x, y) = (mix(from.x + from.w * 0.28, c.w * 0.5), r.y + r.h * 0.5);
        c.triangle(Rect::new(x - size * 0.45, y - size * 0.5, size * 0.9, size), Shape::TriangleRight, ON_COLOR.alpha(shade));
    }

    let said = ease((t - RISE) / 0.4);
    if said > 0.01 {
        let y = c.h * 0.5;
        c.glow(Rect::new(c.w * 0.5 - 1.0, y - 28.0, 2.0, 2.0), skin::accent().alpha(0.22 * said), 300.0, 1.0);
        c.fill(Rect::new(c.w * 0.5 - 1.0, y - 28.0, 2.0, 2.0), skin::accent().alpha(0.4 * said), 0.0);
        let cap = 34.0;
        let wide = icons::wordmark(c, 0.0, -200.0, cap, TEXT.alpha(0.0), TEXT.alpha(0.0));
        icons::wordmark(c, (c.w - wide) * 0.5, y - 46.0, cap, TEXT.alpha(said), skin::accent().alpha(said));
        c.center("Abrindo o jogo", Rect::new(0.0, y + 14.0, c.w, 24.0), BODY, SOFT.alpha(said));
        let bar = Rect::new(c.w * 0.5 - 110.0, y + 56.0, 220.0, 3.0);
        c.fill(bar, skin::edge().alpha(0.6 * said), 1.5);
        // A light that goes from end to end: there is no real progress to show.
        let at = 0.5 - 0.5 * (t * 2.4).cos();
        c.fill(Rect::new(bar.x + (bar.w - 60.0) * at, bar.y, 60.0, 3.0), skin::bright().alpha(said), 1.5);
    }
}

/// Whether the game already has a window of its own on the screen.
fn game_is_there() -> bool {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
        unsafe {
            let mut r = RECT::default();
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || GetWindowRect(hwnd, &mut r).is_err() || r.right - r.left < 600 || r.bottom - r.top < 400 {
                return true.into();
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true.into() };
            let (mut name, mut n) = ([0u16; 1024], 1024);
            let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n);
            let _ = CloseHandle(process);
            let name = String::from_utf16_lossy(&name[..n as usize]).to_lowercase();
            if read.is_ok() && ["\\shinkajogo.exe", "\\shinkanativo.exe"].iter().any(|g| name.ends_with(g)) {
                *(found.0 as *mut bool) = true;
                return false.into();
            }
        }
        true.into()
    }
    let mut found = false;
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut found as isize)) };
    found
}

fn play(shared: &Shared, place: Place, from: Rect, look: &Look) -> Result<()> {
    let window = Glass::new(place)?;
    let mut player = Player::new(window.0, place, from, look)?;
    let (mut start, mut looked, mut leaving) = (None::<Instant>, Instant::now(), None::<Instant>);
    let mut shown = false;
    loop {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if matches!(msg.message, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                    shared.leave.store(true, Relaxed);
                }
                DispatchMessageW(&msg);
            }
        }
        player.chain.pace();
        let t = start.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        let gone = leaving.map_or(0.0, |l| l.elapsed().as_secs_f32() / LEAVE);
        if gone >= 1.0 {
            return Ok(());
        }
        player.draw(t, gone, false)?;
        if !shown {
            shown = true;
            unsafe {
                let _ = ShowWindow(window.0, SW_SHOWNOACTIVATE);
            }
        }
        if t > RISE + 0.5 {
            shared.covered.store(true, Relaxed);
            // Nothing moves fast any more. The game needs the PC more than this does.
            std::thread::sleep(Duration::from_millis(12));
        }
        if leaving.is_none() {
            let mut now = shared.leave.load(Relaxed) || t > PATIENCE;
            if t > RISE + 0.5 && looked.elapsed() > Duration::from_millis(150) {
                looked = Instant::now();
                now |= game_is_there();
            }
            if now {
                leaving = Some(Instant::now());
            }
        }
    }
}

/// Real frames of the leap over a plain desktop, for looking at them.
pub fn shots(out: &Path, look: &Look) -> Result<()> {
    let place = Place { x: 0, y: 0, w: 1360, h: 850, scale: 1.0 };
    let window = Glass::new(place)?;
    let mut player = Player::new(window.0, place, Rect::new(90.0, 520.0, 300.0, 56.0), look)?;
    for (n, (t, gone)) in [(0.0, 0.0), (0.12, 0.0), (0.24, 0.0), (0.33, 0.0), (0.42, 0.0), (0.55, 0.0), (0.8, 0.0), (1.4, 0.0), (1.8, 0.5)].into_iter().enumerate() {
        let mut image = player.draw(t, gone, true)?.context("quadro")?;
        desk(&mut image);
        larp_ui::soft::write_png(&image, &out.join(format!("iniciar-{n:02}.png")))?;
    }
    Ok(())
}
