//! The Win32 window and its D3D12 swap chain. Adapted from the original launcher's surface
//! (GPL-3.0): same renderer, with WARP and a software copy as fallbacks.
use crate::{
    app::{Act, App, Cursor, Effect, Input, Key, Tone},
    core::{
        launching::{Phase, Watch},
        prefs::{Prefs, adopt_profile_state, state_dir},
    },
    leap::Leap,
    opening::{Opening, Place},
};
use anyhow::{Context, Result, ensure};
use larp_ui::{
    primitives::{FramePacket, OutputSpec, Rect, SLOT_MIDDLE},
    raster::Image,
    resolve::OutputMode,
    text::GlyphAtlas,
};
use larp_ui_d3d12::{
    device::{AdapterKind, Gpu},
    renderer::{Background, ExternalTarget, OneShot, UiRenderer},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    sync::Arc,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D12::*,
            DirectComposition::*,
            Dwm::*,
            Dxgi::{Common::*, *},
            Gdi::*,
        },
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Interface, PCWSTR, w},
};

const WM_MOUSELEAVE: u32 = 0x02a3;
const WM_NCMOUSELEAVE: u32 = 0x02a2;
const WM_WAKE: u32 = WM_APP + 1;
/// A click on the icon beside the clock, or a second start while the window is there.
const WM_TRAY: u32 = WM_APP + 2;
const CLASS: PCWSTR = w!("ShinkaLauncherWindow");
const TITLE: PCWSTR = w!("Shinka Launcher");
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const RTV: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM_SRGB;
const FLAGS: DXGI_SWAP_CHAIN_FLAG = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;

pub(crate) struct Chain {
    pub gpu: Gpu,
    ui: UiRenderer,
    swap: IDXGISwapChain3,
    latency: HANDLE,
    heap: ID3D12DescriptorHeap,
    cmd: OneShot,
    /// The two latest backgrounds, by revision.
    backgrounds: Vec<(u64, Background)>,
    atlas: u64,
    pub occluded: bool,
    /// Keeps a see-through window composed. Only the opening has one.
    _glass: Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionVisual)>,
}

/// What a frame shows, besides its shapes.
pub(crate) enum Below<'a> {
    /// The whole background, with its revision.
    Whole(&'a Image, u64),
    /// Pieces over a transparent window.
    Parts { fill: (&'a [[u32; 4]], [f32; 4]), copies: Vec<(&'a Background, [u32; 4], (u32, u32))> },
}
impl Drop for Chain {
    fn drop(&mut self) {
        let _ = self.gpu.idle();
        if !self.latency.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.latency);
            }
        }
    }
}

impl Chain {
    pub fn new(hwnd: HWND, spec: OutputSpec, kind: AdapterKind, see_through: bool) -> Result<Self> {
        unsafe {
            let mut gpu = Gpu::new(kind, false)?;
            let ui = UiRenderer::new(&mut gpu, spec, Default::default(), OutputMode::SdrUnorm)?;
            ui.gate().publish(SLOT_MIDDLE);
            let heap = gpu.device.CreateDescriptorHeap::<ID3D12DescriptorHeap>(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: 1,
                ..Default::default()
            })?;
            let cmd = OneShot::new(&gpu.device)?;
            cmd.list.Close()?;
            let factory: IDXGIFactory5 = CreateDXGIFactory1()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: spec.width,
                Height: spec.height,
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                Flags: FLAGS.0 as u32,
                AlphaMode: if see_through { DXGI_ALPHA_MODE_PREMULTIPLIED } else { DXGI_ALPHA_MODE_UNSPECIFIED },
                ..Default::default()
            };
            let mut glass = None;
            let swap: IDXGISwapChain3 = if see_through {
                let swap = factory.CreateSwapChainForComposition(&gpu.queue, &desc, None)?;
                let device: IDCompositionDevice = DCompositionCreateDevice2(None)?;
                let target = device.CreateTargetForHwnd(hwnd, true)?;
                let visual = device.CreateVisual()?;
                visual.SetContent(&swap)?;
                target.SetRoot(&visual)?;
                device.Commit()?;
                glass = Some((device, target, visual));
                swap.cast()?
            } else {
                factory.CreateSwapChainForHwnd(&gpu.queue, hwnd, &desc, None, None)?.cast()?
            };
            factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;
            swap.SetMaximumFrameLatency(1)?;
            let latency = swap.GetFrameLatencyWaitableObject();
            ensure!(!latency.is_invalid(), "Sem objeto de espera do DXGI");
            Ok(Self {
                gpu,
                ui,
                swap,
                latency,
                heap,
                cmd,
                backgrounds: Vec::new(),
                atlas: 0,
                occluded: false,
                _glass: glass,
            })
        }
    }

    fn draw(&mut self, app: &App, capture: bool) -> Result<Option<Image>> {
        self.paint(app.packet(), Some(app.text().atlas()), Below::Whole(&app.backdrop, app.backdrop_rev), capture)
    }

    /// Puts a background in the card's memory. The one used longest ago gives its place.
    fn prepare(&mut self, image: &Image, rev: u64) -> Result<()> {
        if let Some(at) = self.backgrounds.iter().position(|(r, _)| *r == rev) {
            let used = self.backgrounds.remove(at);
            self.backgrounds.push(used);
        } else {
            let new = Background::upload(&mut self.gpu, image)?;
            if self.backgrounds.len() > 1 {
                self.backgrounds.remove(0);
            }
            self.backgrounds.push((rev, new));
        }
        Ok(())
    }

    /// Waits until Windows is ready for another frame.
    pub fn pace(&self) {
        let _ = unsafe { WaitForSingleObject(self.latency, 1000) };
    }

    pub fn paint(&mut self, packet: &FramePacket, atlas: Option<&GlyphAtlas>, below: Below, capture: bool) -> Result<Option<Image>> {
        let spec = packet.spec();
        unsafe {
            if spec != self.ui.spec() {
                self.gpu.idle()?;
                self.swap.ResizeBuffers(2, spec.width, spec.height, FORMAT, FLAGS)?;
                ensure!(self.ui.resize(&mut self.gpu, spec.width, spec.height)? == spec, "Tamanho divergente");
                self.atlas = 0;
            }
            if let Below::Whole(image, rev) = below {
                self.prepare(image, rev)?;
            }
            if let Some(atlas) = atlas
                && self.atlas != atlas.revision()
            {
                self.ui.upload_atlas(&mut self.gpu, atlas)?;
                self.atlas = atlas.revision();
            }
            let buffer: ID3D12Resource = self.swap.GetBuffer(self.swap.GetCurrentBackBufferIndex())?;
            let rtv = self.heap.GetCPUDescriptorHandleForHeapStart();
            self.gpu.device.CreateRenderTargetView(
                &buffer,
                Some(&D3D12_RENDER_TARGET_VIEW_DESC {
                    Format: RTV,
                    ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
                    ..Default::default()
                }),
                rtv,
            );
            let target = ExternalTarget {
                resource: &buffer,
                rtv,
                rtv_format: RTV,
                width: spec.width,
                height: spec.height,
                initial_state: D3D12_RESOURCE_STATE_PRESENT,
                final_state: D3D12_RESOURCE_STATE_PRESENT,
                supports_srv: false,
            };
            self.cmd.reset()?;
            let list = &self.cmd.list;
            match &below {
                Below::Whole(_, rev) => {
                    let found = self.backgrounds.iter().find(|(r, _)| r == rev);
                    found.context("Sem fundo")?.1.restore(list, &target)?;
                }
                Below::Parts { fill, copies } => Background::assemble(list, &target, *fill, copies)?,
            }
            let rec = self.ui.record_into_target(&self.gpu, list, packet, &target, self.gpu.completed()?)?;
            if rec.stamp != Some(packet.stamp()) || rec.draws == 0 {
                if self.ui.frame().has_pending() {
                    self.ui.abandon()?;
                }
                anyhow::bail!("Quadro recusado: {:?}", self.ui.frame().last_rejection());
            }
            if let Err(e) = list.Close() {
                self.ui.abandon()?;
                return Err(e.into());
            }
            // From here the allocator and the upload ring belong to the queue.
            let fence = self.gpu.execute(list)?;
            self.ui.submitted(fence)?;
            self.gpu.wait(fence)?;
            let image = if capture { Some(target.capture_sdr(&mut self.gpu)?) } else { None };
            let hr = self.swap.Present(1, DXGI_PRESENT(0));
            hr.ok()?;
            self.occluded = hr == DXGI_STATUS_OCCLUDED;
            Ok(image)
        }
    }
}

struct Surface {
    hwnd: HWND,
    chain: Option<Chain>,
    /// 0: graphics card, 1: WARP, 2: software copy.
    tier: u8,
    retried: bool,
    logged: bool,
}
impl Drop for Surface {
    fn drop(&mut self) {
        self.chain.take();
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Hides a window that still exists, draws and takes the keyboard, with no effect of Windows' own.
fn cloak(hwnd: HWND, on: bool) {
    let value = i32::from(on);
    unsafe {
        if on {
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, (&value as *const i32).cast(), 4);
        }
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, (&value as *const i32).cast(), 4);
    }
}

/// Windows' own minimize and restore effects, off while the opening plays.
fn system_effects(hwnd: HWND) {
    let off = 0i32;
    let _ = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, (&off as *const i32).cast(), 4) };
}

fn is_dxgi(e: &anyhow::Error, code: windows::core::HRESULT) -> bool {
    use larp_ui_d3d12::renderer::RenderError;
    let direct = e.downcast_ref::<windows::core::Error>();
    let drawn = e.downcast_ref::<RenderError>().and_then(|e| if let RenderError::Device(e) = e { Some(e) } else { None });
    direct.or(drawn).is_some_and(|err| err.code() == code)
}

impl Surface {
    fn new(show: SHOW_WINDOW_CMD, size: Option<(i32, i32)>, hidden: bool) -> Result<Self> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance: HINSTANCE = GetModuleHandleW(None)?.into();
            let icon = LoadIconW(Some(instance), PCWSTR(1 as _))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default();
            RegisterClassW(&WNDCLASSW {
                hInstance: instance,
                lpszClassName: CLASS,
                lpfnWndProc: Some(proc),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: icon,
                ..Default::default()
            });
            let dpi = GetDpiForSystem() as i32;
            let (cw, ch) = size.unwrap_or((1564 * dpi / 96, 980 * dpi / 96));
            let mut r = RECT { right: cw, bottom: ch, ..Default::default() };
            AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), dpi as u32)?;
            // The header is ours, so there is no caption above the content.
            r.top = 0;
            let area = work_area(None);
            let (mut width, mut height) = (r.right - r.left, r.bottom - r.top);
            if size.is_none() {
                width = width.min(area.right - area.left);
                height = height.min(area.bottom - area.top);
            }
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                CLASS,
                TITLE,
                WS_OVERLAPPEDWINDOW,
                area.left + (area.right - area.left - width) / 2,
                area.top + (area.bottom - area.top - height) / 2,
                width,
                height,
                None,
                None,
                Some(instance),
                None,
            )?;
            let dark = 1i32;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const i32).cast(), 4);
            // Title bar in the same ink as the window (BGR). Ignored before Windows 11.
            let ink = 0x00150F07u32;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&ink as *const u32).cast(), 4);
            let edge = 0x00514A2Fu32;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&edge as *const u32).cast(), 4);
            // Asks for the frame again: the first one is made before the window can answer.
            SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
            if hidden {
                cloak(hwnd, true);
            }
            let _ = ShowWindow(hwnd, show);
            let tier = match std::env::var("SHINKA_RENDERER").as_deref() {
                Ok("warp") => 1,
                Ok("soft") => 2,
                _ => 0,
            };
            Ok(Self { hwnd, chain: None, tier, retried: false, logged: false })
        }
    }

    fn name(&self) -> String {
        self.chain.as_ref().map_or_else(|| "cópia por software".into(), |c| format!("D3D12, {}", c.gpu.adapter))
    }

    fn draw(&mut self, app: &mut App, capture: bool) -> Result<Option<Image>> {
        while self.tier < 2 {
            let result = (|| -> Result<_> {
                if self.chain.is_none() {
                    let kind = if self.tier == 0 { AdapterKind::Hardware } else { AdapterKind::Warp };
                    let mut made = Chain::new(self.hwnd, app.packet().spec(), kind, false);
                    // A card that went away is not listed for a moment, and Windows offers its own
                    // software one in its place. The real one is waited for before settling for that.
                    let mut tries = 0;
                    while self.tier == 0 && self.retried && tries < 12 && !made.as_ref().is_ok_and(|c| c.gpu.adapter != SOFTWARE) {
                        drop(made);
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        made = Chain::new(self.hwnd, app.packet().spec(), kind, false);
                        tries += 1;
                    }
                    if tries > 0 {
                        app.log(&format!("Esperou a placa voltar: {} ms", tries * 250));
                    }
                    self.chain = Some(made?);
                }
                let c = self.chain.as_mut().context("Sem superfície")?;
                if !c.occluded {
                    // A late frame is skipped, not an error: the next event draws again.
                    c.pace();
                }
                c.draw(app, capture)
            })();
            match result {
                Ok(image) => {
                    self.note(app);
                    return Ok(image);
                }
                Err(e) => {
                    app.log(&format!("Desenho falhou no nível {}: {e:#}", self.tier));
                    self.chain.take();
                    self.logged = false;
                    let lost = is_dxgi(&e, DXGI_ERROR_DEVICE_REMOVED) || is_dxgi(&e, DXGI_ERROR_DEVICE_RESET);
                    if lost && !self.retried {
                        self.retried = true;
                    } else {
                        self.tier += 1;
                    }
                }
            }
        }
        self.note(app);
        let image = app.software();
        let mut bgra = image.rgba.clone();
        for p in bgra.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        unsafe {
            let dc = GetDC(Some(self.hwnd));
            let (w, h) = (image.width as i32, image.height as i32);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let copied =
                StretchDIBits(dc, 0, 0, w, h, 0, 0, w, h, Some(bgra.as_ptr().cast()), &info, DIB_RGB_COLORS, SRCCOPY);
            ReleaseDC(Some(self.hwnd), dc);
            ensure!(copied > 0, "Cópia para a janela falhou");
        }
        Ok(capture.then_some(image))
    }

    fn note(&mut self, app: &App) {
        if !self.logged {
            app.log(&format!("Janela desenhada por {} em {} ms", self.name(), app.born.elapsed().as_millis()));
            self.logged = true;
        }
    }
}

/// What Windows calls the adapter it draws with when there is no card.
const SOFTWARE: &str = "Microsoft Basic Render Driver";

enum Event {
    Input(Input),
    Released,
    Activated,
    Changed,
    Close,
}
thread_local! {
    static VIEW: RefCell<Weak<RefCell<View>>> = const { RefCell::new(Weak::new()) };
    static QUEUE: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static CURSOR: Cell<Cursor> = const { Cell::new(Cursor::Arrow) };
    static RESIZING: Cell<bool> = const { Cell::new(false) };
    /// Height of the strip that moves the window, and the controls inside it.
    static STRIP: RefCell<(f32, Vec<(Rect, bool)>)> = const { RefCell::new((0.0, Vec::new())) };
}
fn send(event: Event) {
    QUEUE.with_borrow_mut(|q| q.push_back(event));
}

fn show_cursor(cursor: Cursor) {
    let shape = match cursor {
        Cursor::Arrow => IDC_ARROW,
        Cursor::Hand => IDC_HAND,
        Cursor::Text => IDC_IBEAM,
    };
    unsafe {
        if let Ok(handle) = LoadCursorW(None, shape) {
            SetCursor(Some(handle));
        }
    }
}

fn key(code: usize) -> Option<Key> {
    Some(match code {
        8 => Key::Backspace,
        9 => Key::Tab,
        13 => Key::Enter,
        27 => Key::Escape,
        32 => Key::Space,
        33 => Key::PageUp,
        34 => Key::PageDown,
        35 => Key::End,
        36 => Key::Home,
        37 => Key::Left,
        38 => Key::Up,
        39 => Key::Right,
        40 => Key::Down,
        _ => return None,
    })
}

/// Thickness of the invisible border that resizes the window.
fn border(hwnd: HWND) -> i32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

fn client_point(hwnd: HWND, l: LPARAM) -> (f32, f32) {
    let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
    unsafe {
        let _ = ScreenToClient(hwnd, &mut p);
    }
    (p.x as f32, p.y as f32)
}

/// What Windows should do with the pointer over our own header.
fn header_hit(hwnd: HWND, l: LPARAM) -> u32 {
    let (x, y) = client_point(hwnd, l);
    if !unsafe { IsZoomed(hwnd) }.as_bool() && y < border(hwnd) as f32 {
        return HTTOP;
    }
    STRIP.with_borrow(|(high, controls)| match controls.iter().find(|(r, _)| r.contains(x, y)) {
        // Windows 11 offers its window layouts over this one.
        Some((_, true)) => HTMAXBUTTON,
        None if y < *high => HTCAPTION,
        _ => HTCLIENT,
    })
}

/// Draws at once while Windows runs its own resize loop.
fn redraw_now(hwnd: HWND) {
    if let Some(v) = VIEW.with_borrow(Weak::upgrade)
        && let Ok(mut v) = v.try_borrow_mut()
        && v.surface.hwnd == hwnd
    {
        v.render(true);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_NCCALCSIZE if w.0 != 0 => {
                let r = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                let top = r.top;
                let result = DefWindowProcW(hwnd, msg, w, l);
                r.top = top + if IsZoomed(hwnd).as_bool() { border(hwnd) } else { 0 };
                result
            }
            WM_NCHITTEST => {
                let hit = DefWindowProcW(hwnd, msg, w, l);
                if hit.0 as u32 == HTCLIENT { LRESULT(header_hit(hwnd, l) as isize) } else { hit }
            }
            // Our own maximize button, which Windows sees as part of the frame.
            WM_NCMOUSEMOVE | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK if w.0 as u32 == HTMAXBUTTON => {
                let (x, y) = client_point(hwnd, l);
                match msg {
                    WM_NCMOUSEMOVE => {
                        let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE | TME_NONCLIENT,
                            hwndTrack: hwnd,
                            ..Default::default()
                        });
                        send(Event::Input(Input::Move(x, y)));
                    }
                    WM_NCLBUTTONUP => send(Event::Input(Input::Up(x, y))),
                    _ => send(Event::Input(Input::Down(x, y))),
                }
                LRESULT(0)
            }
            WM_NCMOUSELEAVE => {
                send(Event::Released);
                send(Event::Input(Input::Leave));
                DefWindowProcW(hwnd, msg, w, l)
            }
            WM_SIZE => {
                send(Event::Changed);
                redraw_now(hwnd);
                LRESULT(0)
            }
            WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
                RESIZING.set(msg == WM_ENTERSIZEMOVE);
                send(Event::Changed);
                DefWindowProcW(hwnd, msg, w, l)
            }
            WM_SETFOCUS => {
                send(Event::Activated);
                DefWindowProcW(hwnd, msg, w, l)
            }
            WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_WAKE => {
                send(Event::Changed);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                send(Event::Input(Input::Wheel((w.0 >> 16) as i16 as f32 / 120.0)));
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                send(Event::Input(Input::Leave));
                LRESULT(0)
            }
            WM_CAPTURECHANGED | WM_KILLFOCUS => {
                HIGH.set(0);
                send(Event::Released);
                DefWindowProcW(hwnd, msg, w, l)
            }
            WM_CHAR => {
                let unit = w.0 as u16;
                if (0xd800..=0xdbff).contains(&unit) {
                    HIGH.set(unit);
                } else {
                    let lead = HIGH.replace(0);
                    let units = (lead != 0).then_some(lead).into_iter().chain([unit]);
                    for ch in char::decode_utf16(units).flatten().filter(|c| !c.is_control() && *c != ' ') {
                        send(Event::Input(Input::Char(ch)));
                    }
                }
                LRESULT(0)
            }
            WM_KEYDOWN if w.0 == 70 && GetKeyState(VK_CONTROL.0 as i32) < 0 => {
                send(Event::Input(Input::Search));
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let Some(mut k) = key(w.0) else { return DefWindowProcW(hwnd, msg, w, l) };
                if k == Key::Tab && GetKeyState(VK_SHIFT.0 as i32) < 0 {
                    k = Key::BackTab;
                }
                // A held Enter must not press a button twice.
                if k != Key::Enter || l.0 & (1 << 30) == 0 {
                    send(Event::Input(Input::Key(k)));
                }
                LRESULT(0)
            }
            WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => {
                show_cursor(CURSOR.get());
                LRESULT(1)
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let (x, y) = (l.0 as i16 as f32, (l.0 >> 16) as i16 as f32);
                match msg {
                    WM_MOUSEMOVE => {
                        let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            ..Default::default()
                        });
                        send(Event::Input(Input::Move(x, y)));
                    }
                    WM_LBUTTONDOWN => {
                        SetCapture(hwnd);
                        send(Event::Input(Input::Down(x, y)));
                    }
                    _ => {
                        send(Event::Input(Input::Up(x, y)));
                        let _ = ReleaseCapture();
                    }
                }
                LRESULT(0)
            }
            WM_PAINT => {
                send(Event::Changed);
                DefWindowProcW(hwnd, msg, w, l)
            }
            WM_GETMINMAXINFO => {
                let info = &mut *(l.0 as *mut MINMAXINFO);
                let scale = GetDpiForWindow(hwnd).max(96) as i32;
                let area = work_area(Some(hwnd));
                info.ptMinTrackSize = POINT {
                    x: (1024 * scale / 96).min(area.right - area.left),
                    y: (680 * scale / 96).min(area.bottom - area.top),
                };
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_TRAY => {
                if matches!(l.0 as u32, WM_LBUTTONUP | WM_RBUTTONUP) {
                    remove_tray(hwnd);
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                    send(Event::Changed);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                send(Event::Close);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

fn work_area(hwnd: Option<HWND>) -> RECT {
    unsafe {
        let monitor = match hwnd {
            Some(h) => MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST),
            None => MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
        };
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            return info.rcWork;
        }
        RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) }
    }
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

/// Leaves only an icon beside the clock. False when Windows has nowhere to put it: the window then
/// stays minimized on the taskbar, where it can still be reached.
fn to_tray(hwnd: HWND) -> bool {
    unsafe {
        let _ = ShowWindow(hwnd, SW_MINIMIZE);
        let mut data = tray_data(hwnd);
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = GetModuleHandleW(None)
            .and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _)))
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default();
        for (to, from) in data.szTip.iter_mut().zip("Shinka Launcher".encode_utf16()) {
            *to = from;
        }
        let put = Shell_NotifyIconW(NIM_ADD, &data).as_bool();
        if put {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        put
    }
}

fn remove_tray(hwnd: HWND) {
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd)) };
}

/// Whether Windows itself asks applications not to animate.
fn system_reduces_motion() -> bool {
    let mut enabled = 1i32;
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&mut enabled as *mut i32).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    enabled == 0
}

fn pick_folder(hwnd: HWND, title: PCWSTR) -> Result<Option<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)?;
        shown_path(hwnd, &dialog, title)
    }
}

/// Shows the dialog and returns what was chosen, or nothing when it was cancelled.
fn shown_path(hwnd: HWND, dialog: &IFileOpenDialog, title: PCWSTR) -> Result<Option<PathBuf>> {
    unsafe {
        dialog.SetTitle(title)?;
        if let Err(e) = dialog.Show(Some(hwnd)) {
            return if e.code() == ERROR_CANCELLED.to_hresult() { Ok(None) } else { Err(e.into()) };
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        Ok(Some(PathBuf::from(path?)))
    }
}

fn pick_image(hwnd: HWND) -> Result<Option<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST)?;
        dialog.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC { pszName: w!("Imagens"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp") }])?;
        shown_path(hwnd, &dialog, w!("Escolha a imagem da página inicial"))
    }
}

fn open(hwnd: HWND, path: &Path) -> Result<()> {
    ensure!(path.exists(), "{} não existe", path.display());
    let folder = path.parent().map(HSTRING::from).unwrap_or_default();
    let result = unsafe { ShellExecuteW(Some(hwnd), w!("open"), &HSTRING::from(path), None, &folder, SW_SHOW) };
    ensure!(result.0 as usize > 32, "O Windows não abriu {}", path.display());
    Ok(())
}

struct View {
    app: App,
    surface: Surface,
    spec: OutputSpec,
    animating: bool,
    last_error: String,
    /// While it plays, this window works hidden behind it.
    opening: Option<Opening>,
    /// Frames shown since the window took over from the opening.
    shown: Option<u32>,
    /// "Iniciar" on its way to the whole screen.
    leap: Option<Leap>,
    /// The launcher goes away once the game exists and the leap, if any, covers it.
    hides: bool,
    /// Sent beside the clock for the match that is running.
    tray: bool,
}

impl View {
    fn new(app: App, surface: Surface) -> Self {
        Self { app, surface, spec: OutputSpec::new(0, 0, 0), animating: false, last_error: String::new(), opening: None, shown: None, leap: None, hides: false, tray: false }
    }

    /// Returns false while nothing can be seen.
    fn render(&mut self, dirty: bool) -> bool {
        match self.try_render(dirty, false) {
            Ok(shown) => {
                self.last_error.clear();
                shown.is_some()
            }
            Err(e) => {
                let text = format!("{e:#}");
                if text != self.last_error {
                    self.app.log(&format!("Falha ao desenhar: {text}"));
                    self.last_error = text;
                }
                false
            }
        }
    }

    fn try_render(&mut self, dirty: bool, capture: bool) -> Result<Option<Option<Image>>> {
        let hwnd = self.surface.hwnd;
        let mut r = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut r)?;
            if IsIconic(hwnd).as_bool() || r.right <= 0 || r.bottom <= 0 {
                return Ok(None);
            }
            self.app.maximized = IsZoomed(hwnd).as_bool();
            self.app.resizing = RESIZING.get();
            let behind = self.opening.is_some() && self.shown.is_none();
            if let Some(c) = &mut self.surface.chain
                && !behind
                && c.occluded
            {
                let test = c.swap.Present(0, DXGI_PRESENT_TEST);
                test.ok()?;
                c.occluded = test == DXGI_STATUS_OCCLUDED;
                if c.occluded {
                    return Ok(None);
                }
            }
        }
        let size = (r.right as u32, r.bottom as u32);
        if size != (self.spec.width, self.spec.height) {
            self.spec = self.spec.resized(size.0, size.1);
        }
        if !dirty && !self.animating {
            return Ok(Some(None));
        }
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
        self.animating = self.app.frame(self.spec, dpi);
        STRIP.set(self.app.strip());
        if let Some(o) = &self.opening {
            match &mut self.shown {
                Some(n) => *n += 1,
                None => {
                    o.publish(&self.app);
                    // One frame gets the graphics card ready. The rest wait for the window.
                    if self.surface.chain.is_some() || self.surface.tier == 2 {
                        return Ok(Some(None));
                    }
                }
            }
        }
        Ok(Some(self.surface.draw(&mut self.app, capture)?))
    }

    /// Plays the opening over this window, which stays hidden until it ends.
    fn open(&mut self) {
        let (hwnd, prefs) = (self.surface.hwnd, &self.app.prefs);
        self.opening = Some(Opening::start(hwnd, place_of(hwnd), prefs.look, prefs.opening, prefs.look.pace.factor()));
        self.shown = None;
    }

    /// Uses a quiet moment to get the next change of page ready.
    fn rest(&mut self) {
        if let Some((image, rev)) = self.app.prepare_other()
            && let Some(c) = &mut self.surface.chain
            && let Err(e) = c.prepare(image, rev)
        {
            self.last_error = format!("{e:#}");
        }
    }

    /// Grows from the button, or from the middle of the window when the match starts by itself.
    fn leap_from(&self, button: Option<Rect>) -> Leap {
        let (inside, screen) = (place_of(self.surface.hwnd), screen_of(self.surface.hwnd));
        let s = inside.scale;
        let b = button.unwrap_or_else(|| Rect::new(inside.w as f32 * 0.5 - 110.0 * s, inside.h as f32 * 0.5 - 28.0 * s, 220.0 * s, 56.0 * s));
        let from = Rect::new((inside.x - screen.x) as f32 + b.x, (inside.y - screen.y) as f32 + b.y, b.w, b.h);
        Leap::start(Place { scale: s, ..screen }, from, self.app.prefs.look, self.app.start.clone().unwrap_or_else(|| Watch::fixed(Phase::Launching)))
    }

    /// Follows the leap: the launcher hides under it, and it leaves with a match that did not open.
    fn follow(&mut self) {
        if !self.app.game {
            self.hides = false;
        }
        let ended = self.leap.as_ref().is_some_and(|leap| {
            if !self.app.game {
                leap.leave();
            }
            leap.ended()
        });
        // Until the game exists the window stays: it is where the start can still be cancelled.
        if self.hides && self.app.phase().opened() && self.leap.as_ref().is_none_or(|l| l.covered()) {
            self.hides = false;
            self.tray = to_tray(self.surface.hwnd);
        }
        if ended {
            self.leap = None;
        }
    }

    /// Hands the screen over once the opening has ended. Returns whether a new frame is needed.
    fn tend(&mut self) -> bool {
        let Some(o) = &self.opening else { return false };
        match self.shown {
            None if o.finished() => {
                cloak(self.surface.hwnd, false);
                self.shown = Some(0);
                true
            }
            None => false,
            // The first frames may still be on their way to the screen.
            Some(n) if n >= 3 || o.overdue() => {
                self.app.log(&o.report());
                self.opening = None;
                self.shown = None;
                system_effects(self.surface.hwnd);
                true
            }
            Some(_) => true,
        }
    }

    /// Returns true when the window should close.
    fn effect(&mut self, effect: Effect) -> bool {
        match effect {
            Effect::Quit => return true,
            Effect::Open(path) => {
                if let Err(e) = open(self.surface.hwnd, &path) {
                    self.app.say(Tone::Bad, format!("{e:#}"));
                }
            }
            Effect::System(name) => {
                if unsafe { ShellExecuteW(Some(self.surface.hwnd), w!("open"), &HSTRING::from(name), None, None, SW_SHOW) }.0 as usize <= 32 {
                    self.app.say(Tone::Bad, "O Windows não abriu essa tela.");
                }
            }
            Effect::Web(url) => {
                let shown = crate::core::components::official(&url, &self.app.repository())
                    && unsafe { ShellExecuteW(Some(self.surface.hwnd), w!("open"), &HSTRING::from(url.as_str()), None, None, SW_SHOW) }.0 as usize > 32;
                if !shown {
                    self.app.say(Tone::Bad, "O navegador não abriu a página.");
                }
            }
            Effect::Launch(root, hardware) => {
                let button = self.app.play_button();
                self.app.launch(&root, &hardware);
                self.hides = self.app.game && !self.app.prefs.keep_on_play;
                if self.app.leaps() {
                    self.leap = Some(self.leap_from(button));
                }
            }
            Effect::Opening if self.opening.is_none() => {
                cloak(self.surface.hwnd, true);
                self.open();
            }
            Effect::Opening => {}
            Effect::Minimize => unsafe {
                let _ = ShowWindow(self.surface.hwnd, SW_MINIMIZE);
            },
            Effect::Maximize => unsafe {
                let hwnd = self.surface.hwnd;
                let _ = ShowWindow(hwnd, if IsZoomed(hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
            },
            Effect::PickFolder | Effect::PickShaders | Effect::PickPlace | Effect::PickTools | Effect::PickSource | Effect::PickSaves | Effect::PickCover | Effect::PickPackage(_) => {}
        }
        false
    }
}

/// Keeps programs that draw over others (RivaTuner and the like) out of the launcher. They come in
/// through a Windows hook and paint on the opening's see-through window from a queue it does not
/// belong to, and the card is then taken from the whole program. The game, a program of its own, does
/// not inherit this: they still work there.
fn stay_alone() -> windows::core::Result<()> {
    let policy = 1u32;
    unsafe { SetProcessMitigationPolicy(ProcessExtensionPointDisablePolicy, (&raw const policy).cast(), size_of::<u32>()) }
}

struct Instance(HANDLE);

impl Drop for Instance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// One window per state folder's user session. A second start brings the first one forward.
fn claim() -> Result<Option<Instance>> {
    unsafe {
        let handle = CreateMutexW(None, false, w!("Local\\ShinkaLauncherWindowV1"))?;
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return Ok(Some(Instance(handle)));
        }
        if let Ok(hwnd) = FindWindowW(CLASS, TITLE) {
            if !IsWindowVisible(hwnd).as_bool() {
                let _ = PostMessageW(Some(hwnd), WM_TRAY, WPARAM(0), LPARAM(WM_LBUTTONUP as isize));
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(None)
    }
}

/// The whole monitor the window is on.
fn screen_of(hwnd: HWND) -> Place {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) };
    let r = info.rcMonitor;
    Place { x: r.left, y: r.top, w: (r.right - r.left).max(0) as u32, h: (r.bottom - r.top).max(0) as u32, scale: 1.0 }
}

/// The inside of the window on the screen.
fn place_of(hwnd: HWND) -> Place {
    let (mut r, mut at) = (RECT::default(), POINT::default());
    unsafe {
        let _ = GetClientRect(hwnd, &mut r);
        let _ = ClientToScreen(hwnd, &mut at);
        Place { x: at.x, y: at.y, w: r.right.max(0) as u32, h: r.bottom.max(0) as u32, scale: GetDpiForWindow(hwnd).max(96) as f32 / 96.0 }
    }
}

fn start(surface: &Surface) -> Result<App> {
    let target = surface.hwnd.0 as isize;
    let state = state_dir()?;
    adopt_profile_state(&state);
    let mut app = App::new(
        state,
        Arc::new(move || unsafe {
            let _ = PostMessageW(Some(HWND(target as _)), WM_WAKE, WPARAM(0), LPARAM(0));
        }),
    );
    app.system_motion(system_reduces_motion());
    app.start();
    Ok(app)
}

pub fn run() -> Result<()> {
    // Without it the launcher still opens; it only has less protection.
    let _ = stay_alone();
    let Some(instance) = claim()? else { return Ok(()) };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let result = events();
    unsafe { CoUninitialize() };
    if let Some(new) = result? {
        // The new program only opens a window once this one gave up its place.
        drop(instance);
        std::process::Command::new(&new)
            .current_dir(new.parent().context("pasta inválida")?)
            .spawn()
            .context("O Shinka foi atualizado, mas não abriu sozinho")?;
    }
    Ok(())
}

/// Gives unused pages back to Windows. They return on their own if touched again.
fn trim() {
    let _ = unsafe { windows::Win32::System::ProcessStatus::K32EmptyWorkingSet(GetCurrentProcess()) };
}

/// Runs the window until it closes. Returns the program to open next, after an update.
fn events() -> Result<Option<PathBuf>> {
    let state = state_dir()?;
    adopt_profile_state(&state);
    let prefs = Prefs::load(&state);
    let opens = !prefs.no_opening && !prefs.reduce_motion && !system_reduces_motion();
    let surface = Surface::new(SW_SHOW, None, opens)?;
    let hwnd = surface.hwnd;
    // Its window has its own thread, so nothing the launcher loads can make it stutter.
    let opening = opens.then(|| {
        let (place, look) = (place_of(hwnd), prefs.look);
        Opening::start(hwnd, place, look, prefs.opening, look.pace.factor())
    });
    let app = start(&surface)?;
    let mut view = View::new(app, surface);
    view.opening = opening;
    let view = Rc::new(RefCell::new(view));
    VIEW.with_borrow_mut(|v| *v = Rc::downgrade(&view));
    let mut dirty = true;
    let mut trimmed = false;
    'events: loop {
        let mut msg = MSG::default();
        unsafe {
            for _ in 0..64 {
                if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    break;
                }
                if msg.message == WM_QUIT {
                    break 'events;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        while let Some(event) = QUEUE.with_borrow_mut(VecDeque::pop_front) {
            dirty = true;
            let mut v = view.borrow_mut();
            if let (Some(o), Event::Input(input)) = (&v.opening, &event) {
                // Nothing is on screen to be used yet. A key or a click only hurries the opening.
                if matches!(input, Input::Down(..) | Input::Key(_)) {
                    o.skip();
                }
                continue;
            }
            let effect = match event {
                Event::Input(input) => v.app.input(input),
                Event::Close => v.app.close(),
                Event::Released => {
                    v.app.release();
                    None
                }
                Event::Activated => {
                    v.app.check_activity();
                    None
                }
                Event::Changed => None,
            };
            if let Some(kind @ (Effect::PickFolder | Effect::PickShaders | Effect::PickPlace | Effect::PickTools | Effect::PickSource | Effect::PickSaves | Effect::PickCover | Effect::PickPackage(_))) = effect {
                let title = match kind {
                    Effect::PickTools => w!("Escolha a pasta das ferramentas"),
                    Effect::PickShaders | Effect::PickPlace => w!("Escolha para onde levar os shaders (pode ser em outro disco)"),
                    Effect::PickPackage(ref id) if id == crate::core::setup::NEURAL => w!("Escolha a pasta onde está o nvngx_dlssnr.dll"),
                    Effect::PickPackage(_) => w!("Escolha a pasta onde está o pacote oficial"),
                    Effect::PickSource => w!("Escolha a pasta do jogo de origem (a que tem o executável e os arquivos .rpf)"),
                    Effect::PickSaves => w!("Escolha a pasta do outro port, ou a pasta com os jogos salvos dele"),
                    _ => w!("Escolha a instalação preparada (a pasta do ShinkaJogo.exe)"),
                };
                // The dialog runs its own message loop, so the view must not stay borrowed.
                drop(v);
                let picked = if matches!(kind, Effect::PickCover) { pick_image(hwnd) } else { pick_folder(hwnd, title) };
                let mut v = view.borrow_mut();
                match picked {
                    Ok(Some(path)) => {
                        v.app.act(match kind {
                            Effect::PickTools => Act::UseTools(path),
                            Effect::PickSource => Act::UseSource(path),
                            Effect::PickSaves => Act::First(crate::app::first::FirstAct::UseSaves(path)),
                            Effect::PickCover => Act::UseCover(path),
                            Effect::PickShaders => Act::MoveShaders(path),
                            Effect::PickPlace => Act::First(crate::app::first::FirstAct::Place(Some(path))),
                            Effect::PickPackage(id) => Act::Lab(crate::app::lab::LabAct::UsePackage(id, path)),
                            _ => Act::Use(path),
                        });
                    }
                    Ok(None) => {}
                    Err(e) => v.app.say(Tone::Bad, format!("{e:#}")),
                }
            } else if effect.is_some_and(|e| v.effect(e)) {
                break 'events;
            }
        }
        let mut v = view.borrow_mut();
        dirty |= v.app.poll();
        if v.app.restart.is_some() {
            break;
        }
        if let Some(effect) = v.app.pending.take()
            && v.effect(effect)
        {
            break;
        }
        v.follow();
        // The match is over, or never opened: the window comes back to say so, without taking the focus.
        if v.tray && !v.app.game {
            v.tray = false;
            if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
                remove_tray(hwnd);
                let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
                let _ = unsafe { ShowWindow(hwnd, SW_RESTORE) };
                dirty = true;
            }
        }
        dirty |= v.tend();
        let visible = v.render(dirty);
        dirty = !visible;
        // Minimized, usually while the game runs: the card's surfaces and driver memory are given
        // back. The next visible frame makes them again.
        if unsafe { IsIconic(hwnd) }.as_bool() && v.opening.is_none() && v.surface.chain.take().is_some() {
            trim();
        }
        if visible && !v.animating && v.opening.is_none() && !RESIZING.get() {
            v.rest();
        }
        // Once, when the start is over: what only the start used leaves physical memory.
        if !trimmed && !v.animating && v.opening.is_none() && v.app.born.elapsed().as_secs() >= 5 {
            trim();
            trimmed = true;
        }
        let cursor = v.app.cursor();
        if CURSOR.replace(cursor) != cursor && v.app.pointer_inside() {
            show_cursor(cursor);
        }
        // Idle windows sleep until something happens: there is no refresh timer.
        let wait = if v.opening.is_some() {
            4
        } else if v.leap.is_some() && !v.animating {
            40
        } else if !visible {
            500
        } else if v.animating {
            if v.surface.tier == 0 { 0 } else { 16 }
        } else {
            v.app.next_timer().map_or(u32::MAX, |d| d.as_millis() as u32 + 1)
        };
        let wait = if trimmed { wait } else { wait.min(1000) };
        drop(v);
        if QUEUE.with_borrow(VecDeque::is_empty) {
            unsafe { MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        }
    }
    VIEW.with_borrow_mut(|v| *v = Weak::new());
    let next = view.borrow_mut().app.restart.take();
    Ok(next)
}

/// Draws one real frame in a real window without taking the focus, and saves what the GPU made.
pub fn capture(out: &Path, size: (i32, i32), page: Option<crate::app::Page>) -> Result<String> {
    let surface = Surface::new(SW_SHOWNOACTIVATE, Some(size), false)?;
    let mut app = start(&surface)?;
    app.settle();
    if let Some(page) = page {
        app.go(page);
        app.settle();
    }
    let mut view = View::new(app, surface);
    let mut image = None;
    for _ in 0..40 {
        image = view.try_render(true, true)?.flatten();
    }
    let image = image.context("A janela não apareceu")?;
    larp_ui::soft::write_png(&image, out)?;
    Ok(format!("{} × {}, {}", image.width, image.height, view.surface.name()))
}

/// Uses the real window for a few seconds and measures the time between the frames it shows.
pub fn pace(size: (u32, u32)) -> Result<String> {
    let surface = Surface::new(SW_SHOWNOACTIVATE, Some((size.0 as i32, size.1 as i32)), false)?;
    let mut app = start(&surface)?;
    app.system_motion(false);
    app.settle();
    let mut view = View::new(app, surface);
    let mut out = String::new();
    let mut run = |view: &mut View, name: &str, frames: usize, step: &mut dyn FnMut(&mut App, usize)| -> Result<()> {
        let mut marks = Vec::new();
        for i in 0..frames {
            step(&mut view.app, i);
            view.app.poll();
            view.try_render(true, false)?;
            marks.push(std::time::Instant::now());
        }
        out += &format!("{name}: {}\n", crate::opening::rhythm(&marks));
        Ok(())
    };
    run(&mut view, "aquecimento", 90, &mut |_, _| {})?;
    view.rest();
    let pages = crate::app::Page::all();
    run(&mut view, "ponteiro sobre a página inicial", 360, &mut |app, i| {
        app.input(Input::Move(60.0 + i as f32 * 3.0, 560.0));
    })?;
    run(&mut view, "trocar de página", 540, &mut |app, i| {
        if i % 36 == 0 {
            app.go(pages[i / 36 % pages.len()]);
        }
    })?;
    view.app.go(crate::app::Page::Style);
    run(&mut view, "rolar a Personalização", 360, &mut |app, i| {
        app.input(Input::Move(300.0, 400.0));
        if i % 12 == 0 {
            app.input(Input::Wheel(if i < 180 { -1.0 } else { 1.0 }));
        }
    })?;
    view.app.go(crate::app::Page::Home);
    run(&mut view, "rolar a página inicial", 360, &mut |app, i| {
        if i % 12 == 0 {
            app.input(Input::Wheel(if i / 60 % 2 == 0 { -1.0 } else { 1.0 }));
        }
    })?;
    // The largest interface is where the picture itself scrolls. Not saved.
    view.app.prefs.look.size = crate::ui::skin::Size::Huge;
    run(&mut view, "rolar a página inicial na interface maior", 360, &mut |app, i| {
        if i % 12 == 0 {
            app.input(Input::Wheel(if i / 60 % 2 == 0 { -1.0 } else { 1.0 }));
        }
    })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_that_went_away_is_recognised_wherever_it_was_noticed() {
        let gone = || windows::core::Error::from(DXGI_ERROR_DEVICE_REMOVED);
        let drawing = larp_ui_d3d12::renderer::RenderError::Device(gone());
        assert!(is_dxgi(&gone().into(), DXGI_ERROR_DEVICE_REMOVED));
        assert!(is_dxgi(&drawing.into(), DXGI_ERROR_DEVICE_REMOVED));
        assert!(!is_dxgi(&gone().into(), DXGI_ERROR_DEVICE_RESET));
        assert!(!is_dxgi(&anyhow::anyhow!("outro"), DXGI_ERROR_DEVICE_REMOVED));
    }
}
