//! Muelle-sj: the menu bar on the dock's line ("Menu bar with the dock").
//!
//! On a display whose dock is on the bottom, left or right edge, the bar's
//! items can sit on the dock's edge instead of across the top: a strip along
//! the whole edge, the dock resting just inside it, the circle (and the
//! app's name, across) at its start and every other item of the bar from
//! its far end, the island's music player and AI usage included. A side
//! strip stacks them, centred in its column.
//!
//! The strip draws what the primary bar reads (its `Look`), so it reads
//! nothing itself. Its items open what the bar's open; the bar's own popups
//! (the music and usage panels, the volume slider) open from the bar's
//! window, moved beside the item (see `panel_origin`).

use anyhow::Result;
use muelle_config::MenuBarIcon;
use muelle_core::frame::DockEdge;
use muelle_shell::{launcher, status::Network, system};
use windows::{
    UI::Composition::{ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_OR, SetWindowRgn,
        },
        System::{LibraryLoader::GetModuleHandleW, WinRT::Composition::ICompositorDesktopInterop},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GW_HWNDNEXT, GetWindow, HWND_TOPMOST,
            IDC_ARROW, LoadCursorW, MA_NOACTIVATE, RegisterClassW, SWP_HIDEWINDOW, SWP_NOACTIVATE,
            SWP_SHOWWINDOW, SetWindowPos, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
            WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_POPUP,
        },
    },
    core::{Interface, w},
};
use windows_numerics::{Vector2, Vector3};

use crate::{
    gfx::{Gfx, Ink, LabelBrush},
    menu::Placement,
};

use super::{
    Action, HIT_SLOP, Island, Look, MONITOR_FONT, MenuBar, SIDE_MARGIN, glyph, icon_side,
    paint::{add_rounded_box, rgba},
    render::NAME_LIFT,
};

/// How thick each item's capsule is, and the room between capsules, in
/// logical pixels.
const CAPSULE: f32 = 34.0;
const CAPSULE_GAP: f32 = 8.0;

/// Where a strip goes, worked out by the dock for each display that has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripSpec {
    /// The display's whole screen.
    pub screen: RECT,
    /// The strip itself on screen: along the dock's edge, as thick as the
    /// dock and the gaps on both sides of it.
    pub rect: RECT,
    pub edge: DockEdge,
    /// Where the dock is along the edge, in screen pixels (x across the
    /// bottom, y down a side).
    pub dock: (i32, i32),
    /// The dock's side toward the middle of the screen (y on the bottom, x
    /// on a side): panels opened from the strip open past it.
    pub inner: i32,
    pub scale: f32,
    /// Shown while the dock on this display is.
    pub visible: bool,
    /// The dock's two windows on this display (drawing and input), for the
    /// strip to stay under both.
    pub below: Option<(isize, isize)>,
    /// "Dim the menu bar on other displays": the user works on another one.
    pub dimmed: bool,
}

/// How opaque a dimmed strip is, as the bar's copies on other displays.
const DIMMED_OPACITY: f32 = 0.5;

/// What a press on a strip needs of the dock: a menu, from `anchor`, on the
/// `placement` side of it.
pub enum StripPress {
    /// The circle at `button` on screen.
    SystemMenu {
        button: RECT,
        anchor: POINT,
        placement: Placement,
    },
    /// The input language menu.
    InputMenu { anchor: POINT, placement: Placement },
    /// One of the bar's own panels (music, AI usage, volume), beside the
    /// item: see `MenuBar::toggle_strip_panel`.
    Panel(PanelRequest),
}

/// A panel of the bar asked for by a strip's item.
pub struct PanelRequest {
    pub(super) island: Island,
    pub(super) anchor: StripAnchor,
}

/// The strip item a panel opens beside, on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StripAnchor {
    pub(super) edge: DockEdge,
    /// The strip and the item on it.
    pub(super) strip: RECT,
    pub(super) item: RECT,
    /// The dock's inner side (see `StripSpec::inner`).
    pub(super) inner: i32,
    /// The strip's display.
    pub(super) screen: RECT,
}

/// Where the bar's window goes so that its panel, `span` across the window
/// and `top` down it, `height` tall, opens beside `anchor`'s item: off the
/// strip toward the middle of the screen, past the dock and `gap` from it,
/// level with the item (centred on it across the bottom), and on the
/// strip's display.
pub(super) fn panel_origin(
    anchor: StripAnchor,
    span: (f32, f32),
    top: f32,
    height: f32,
    gap: f32,
) -> (i32, i32) {
    let width = span.1 - span.0;
    let screen = anchor.screen;
    // Between `low` and `high`, `low` winning on a display too small.
    let within = |value: f32, low: f32, high: f32| value.min(high).max(low);
    let level = within(
        anchor.item.top as f32,
        screen.top as f32 + gap,
        screen.bottom as f32 - gap - height,
    );
    let (left, panel_top) = match anchor.edge {
        DockEdge::Bottom => (
            within(
                (anchor.item.left + anchor.item.right) as f32 / 2.0 - width / 2.0,
                screen.left as f32 + gap,
                screen.right as f32 - gap - width,
            ),
            anchor.strip.top.min(anchor.inner) as f32 - gap - height,
        ),
        DockEdge::Left => (anchor.strip.right.max(anchor.inner) as f32 + gap, level),
        DockEdge::Right => (
            anchor.strip.left.min(anchor.inner) as f32 - gap - width,
            level,
        ),
    };
    (
        (left - span.0).round() as i32,
        (panel_top - top).round() as i32,
    )
}

/// The side of the strip toward the middle of the screen, where its menus
/// open.
fn placement(edge: DockEdge) -> Placement {
    match edge {
        DockEdge::Bottom => Placement::Above,
        DockEdge::Left => Placement::Right,
        DockEdge::Right => Placement::Left,
    }
}

pub(super) struct Strip {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    spec: StripSpec,
    /// What it was last drawn from, so an unchanged look draws nothing.
    drawn: Option<(StripSpec, Look)>,
    /// Clickable boxes, in window pixels: left, top, right, bottom.
    zones: Vec<([f32; 4], Action)>,
    /// Where it was last put, to move it only when that changes.
    shown: Option<Placed>,
    /// The capsules drawn, in window pixels: left, top, right, bottom.
    capsules: Vec<[f32; 4]>,
}

/// Whether a strip shows, where, under which dock windows, and dimmed.
type Placed = (bool, RECT, Option<(isize, isize)>, bool);

impl Drop for Strip {
    fn drop(&mut self) {
        // SAFETY: Our own window, destroyed once.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn strip_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = || ((l.0 & 0xFFFF) as i16 as f32, (l.0 >> 16) as i16 as f32);
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // The hidden-icons flyout tells a press that closes it from one that
        // opens it by this.
        WM_LBUTTONDOWN => launcher::note_menu_bar_press(),
        WM_LBUTTONUP => {
            let (x, y) = at();
            crate::app::menu_bar_strip_pressed(hwnd.0 as isize, x, y, false);
            return LRESULT(0);
        }
        WM_RBUTTONUP => {
            let (x, y) = at();
            crate::app::menu_bar_strip_pressed(hwnd.0 as isize, x, y, true);
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: Default handling for our own window.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

impl Strip {
    fn create(gfx: &Gfx, spec: StripSpec) -> Result<Self> {
        let class = w!("MuelleMenuBarStrip");
        // SAFETY: Class registration and window creation on the UI thread;
        // the window is destroyed in `Drop`.
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None)?;
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(strip_proc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: class,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                w!("Muelle"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            let _ = system::enable_host_backdrop(hwnd.0 as isize);
            hwnd
        };
        // SAFETY: `hwnd` is the live window created above.
        let target = unsafe {
            gfx.compositor
                .cast::<ICompositorDesktopInterop>()?
                .CreateDesktopWindowTarget(hwnd, true)?
        };
        system::set_window_transitions(hwnd.0 as isize, false);
        let root = gfx.compositor.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        Ok(Self {
            hwnd,
            _target: target,
            root,
            spec,
            drawn: None,
            zones: Vec::new(),
            shown: None,
            capsules: Vec::new(),
        })
    }

    /// Limits the window to its capsules: the strip between them shows and
    /// takes clicks for what is behind it (the desktop, a window).
    fn clip_to_capsules(&self) {
        // SAFETY: Regions made here; the one given to the window becomes
        // the system's, the others are deleted.
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            for &[left, top, right, bottom] in &self.capsules {
                let round = (bottom - top).min(right - left) as i32 + 1;
                let part = CreateRoundRectRgn(
                    left as i32,
                    top as i32,
                    right.ceil() as i32 + 1,
                    bottom.ceil() as i32 + 1,
                    round,
                    round,
                );
                CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
                let _ = DeleteObject(part.into());
            }
            if SetWindowRgn(self.hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
            }
        }
    }

    /// Puts the window where the spec says, under the dock, shown or not.
    fn place(&mut self) -> Result<()> {
        let spec = self.spec;
        let state = (spec.visible, spec.rect, spec.below, spec.dimmed);
        if self.shown == Some(state) {
            return Ok(());
        }
        self.shown = Some(state);
        self.root
            .SetOpacity(if spec.dimmed { DIMMED_OPACITY } else { 1.0 })?;
        let r = spec.rect;
        let after = spec.below.map_or(HWND_TOPMOST, |(first, second)| {
            HWND(lower_of(first, second) as _)
        });
        let show = if spec.visible {
            SWP_SHOWWINDOW
        } else {
            SWP_HIDEWINDOW
        };
        // SAFETY: Our own live window.
        unsafe {
            SetWindowPos(
                self.hwnd,
                Some(after),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | show,
            )?;
        }
        Ok(())
    }

    /// The item under `(x, y)` (window pixels), with its box on screen.
    fn hit(&self, x: f32, y: f32) -> Option<(Action, RECT)> {
        self.zones
            .iter()
            .find(|([l, t, r, b], _)| x >= *l && x < *r && y >= *t && y < *b)
            .map(|([l, t, r, b], action)| {
                let origin = self.spec.rect;
                (
                    *action,
                    RECT {
                        left: origin.left + *l as i32,
                        top: origin.top + *t as i32,
                        right: origin.left + r.ceil() as i32,
                        bottom: origin.top + b.ceil() as i32,
                    },
                )
            })
    }
}

/// The lower in z-order of two windows (the one further down the list), for
/// a strip to go under both.
fn lower_of(first: isize, second: isize) -> isize {
    let mut next = HWND(first as _);
    // A bounded walk down from `first`: finding `second` means it is lower.
    for _ in 0..512 {
        // SAFETY: Only reads the z-order.
        match unsafe { GetWindow(next, GW_HWNDNEXT) } {
            Ok(window) if !window.is_invalid() => {
                if window.0 as isize == second {
                    return second;
                }
                next = window;
            }
            _ => break,
        }
    }
    first
}

/// What a strip's drawing depends on in its spec: not whether it shows.
fn shape(spec: &StripSpec) -> StripSpec {
    StripSpec {
        visible: true,
        below: None,
        dimmed: false,
        ..*spec
    }
}

/// Where a menu or Windows panel opened from `item` (on screen) should hang:
/// off the strip, toward the middle of the screen.
fn anchor(edge: DockEdge, strip: RECT, item: RECT) -> POINT {
    let mid = |a: i32, b: i32| a + (b - a) / 2;
    match edge {
        DockEdge::Bottom => POINT {
            x: mid(item.left, item.right),
            y: strip.top,
        },
        DockEdge::Left => POINT {
            x: strip.right,
            y: mid(item.top, item.bottom),
        },
        DockEdge::Right => POINT {
            x: strip.left,
            y: mid(item.top, item.bottom),
        },
    }
}

/// A short clock for a side strip, from the bar's: its time ("1:16" of
/// "12월 12일 토 오전 1:16") and the morning or afternoon word beside it
/// ("오전", "PM"), when there is one.
fn clock_lines(clock: &str) -> (String, Option<String>) {
    let words: Vec<&str> = clock.split_whitespace().collect();
    let Some(at) = words.iter().rposition(|word| word.contains(':')) else {
        return (clock.trim().to_owned(), None);
    };
    let mark =
        |word: &&&str| word.chars().count() <= 2 && !word.chars().any(|c| c.is_ascii_digit());
    let beside = words
        .get(at + 1)
        .filter(mark)
        .or_else(|| at.checked_sub(1).and_then(|i| words.get(i)).filter(mark));
    (words[at].to_owned(), beside.map(|word| (*word).to_owned()))
}

impl MenuBar {
    /// Muelle-sj: the strips on the dock's line, one per display that has
    /// one. Each is made, moved, shown or hidden as `specs` say, and drawn
    /// from the bar's look.
    pub fn set_strips(&mut self, gfx: &Gfx, specs: &[StripSpec]) -> Result<()> {
        self.strips
            .retain(|strip| specs.iter().any(|spec| spec.screen == strip.spec.screen));
        let mut redraw = false;
        for spec in specs {
            if !self
                .strips
                .iter()
                .any(|strip| strip.spec.screen == spec.screen)
            {
                self.strips.push(Strip::create(gfx, *spec)?);
            }
            if let Some(strip) = self
                .strips
                .iter_mut()
                .find(|strip| strip.spec.screen == spec.screen)
            {
                strip.spec = *spec;
                redraw |= strip.drawn.as_ref().map(|(shape, _)| *shape) != Some(shape(spec));
            }
        }
        // Called on every frame of the dock: the look is compared only when
        // a strip has moved.
        if redraw {
            return self.draw_strips(gfx);
        }
        self.strips.iter_mut().try_for_each(Strip::place)
    }

    /// Redraws the strips whose look or place changed, then places them.
    pub(super) fn draw_strips(&mut self, gfx: &Gfx) -> Result<()> {
        if self.strips.is_empty() {
            return Ok(());
        }
        let Some(look) = self.look.clone() else {
            return Ok(());
        };
        let mut strips = std::mem::take(&mut self.strips);
        let result = strips.iter_mut().try_for_each(|strip| {
            let drawn_for = shape(&strip.spec);
            let same = strip
                .drawn
                .as_ref()
                .is_some_and(|(shape, drawn)| *shape == drawn_for && *drawn == look);
            if !same {
                self.draw_strip(gfx, strip, &look)?;
                strip.drawn = Some((drawn_for, look.clone()));
            }
            strip.place()
        });
        self.strips = strips;
        result
    }

    #[expect(
        clippy::too_many_lines,
        reason = "One pass lays out both ends of the strip, as `build` does for the bar"
    )]
    fn draw_strip(&self, gfx: &Gfx, strip: &mut Strip, look: &Look) -> Result<()> {
        let c = &gfx.compositor;
        let spec = strip.spec;
        let scale = spec.scale;
        let px = |logical: f32| (logical * scale).round();
        let (width, height) = (
            (spec.rect.right - spec.rect.left) as f32,
            (spec.rect.bottom - spec.rect.top) as f32,
        );
        let across = spec.edge.is_vertical();
        let ink = if look.light { Ink::Dark } else { Ink::Light };
        let root = c.CreateContainerVisual()?;
        root.SetSize(Vector2::new(width, height))?;
        let layers = root.Children()?;
        // No band behind the items: each sits on a rounded capsule of its
        // own, and the rest of the strip is see-through (and click-through,
        // see `clip_to_capsules`).
        let thick = px(CAPSULE);
        let middle = (if across { width } else { height }) / 2.0;
        let (fill, border) = if look.light {
            (rgba(246, 246, 248, 225), rgba(0, 0, 0, 22))
        } else {
            (rgba(32, 32, 36, 220), rgba(255, 255, 255, 26))
        };
        let capsules = std::cell::RefCell::new(Vec::new());
        // A capsule from `start`, `size` long along the strip and `wide`
        // across it.
        let capsule = |start: f32, size: f32, wide: f32| -> Result<()> {
            let (x, y, w, h) = if across {
                (middle - wide / 2.0, start, wide, size)
            } else {
                (start, middle - wide / 2.0, size, wide)
            };
            let (x, y) = (x.round(), y.round());
            let round = w.min(h) / 2.0;
            add_rounded_box(c, &layers, x, y, w, h, round, fill, Some(border))?;
            capsules.borrow_mut().push([x, y, x + w, y + h]);
            Ok(())
        };
        let mut zones = Vec::new();
        let slop = px(HIT_SLOP);
        // An item at `(left, top)`, shrunk to `fit` across if wider.
        let put =
            |item: &LabelBrush, left: f32, top: f32, fit: Option<f32>| -> Result<SpriteVisual> {
                let visual = c.CreateSpriteVisual()?;
                visual.SetSize(Vector2::new(item.width, item.height))?;
                let shrink = fit.map_or(1.0, |room| (room / item.width).min(1.0));
                visual.SetOffset(Vector3::new(left.round(), top.round(), 0.0))?;
                if shrink < 1.0 {
                    visual.SetScale(Vector3::new(shrink, shrink, 1.0))?;
                }
                visual.SetBrush(&item.brush)?;
                layers.InsertAtTop(&visual)?;
                Ok(visual)
            };

        // The circle, at the start.
        let mut start_end = px(SIDE_MARGIN);
        if look.widgets.circle {
            let shown = if look.widgets.icon == MenuBarIcon::Custom && self.picture.is_none() {
                MenuBarIcon::Ring
            } else {
                look.widgets.icon
            };
            let side = px(icon_side(shown));
            // In a circle of its own at the start.
            capsule(start_end, thick, thick)?;
            let along = start_end + (thick - side) / 2.0;
            let off = (middle - side / 2.0).round();
            let (left, top) = if across {
                (off, along.round())
            } else {
                (along.round(), off)
            };
            let icon = self.menu_icon(gfx, look, shown, side, false, false)?;
            icon.SetOffset(Vector3::new(left, top, 0.0))?;
            layers.InsertAtTop(&icon)?;
            if look.widgets.circle_menu {
                // From the screen's corner, as on the bar.
                zones.push((
                    if across {
                        [0.0, 0.0, width, start_end + thick + slop]
                    } else {
                        [0.0, 0.0, start_end + thick + slop, height]
                    },
                    Action::SystemMenu,
                ));
            }
            start_end += thick;
        }
        // The status items, from the far end inward, as the bar has them.
        let status = look.status;
        let symbol = |layers: &[(char, f32)]| gfx.glyph_brush(layers, scale, ink);
        let mut items: Vec<(Vec<LabelBrush>, Action)> = Vec::new();
        if look.widgets.notifications {
            items.push((
                vec![symbol(&[(glyph::NOTIFICATIONS, 1.0)])?],
                Action::Notifications,
            ));
        }
        if across {
            let (time, before) = clock_lines(&look.clock);
            let mut lines = vec![gfx.text_brush(&time, scale, false, ink)?];
            if let Some(before) = before {
                lines.insert(0, gfx.text_brush_sized(&before, scale, 10.0, false, ink)?);
            }
            items.push((lines, Action::Clock));
        } else {
            items.push((
                vec![gfx.text_brush(&look.clock, scale, false, ink)?],
                Action::Clock,
            ));
        }
        items.push((
            vec![gfx.control_center_brush(scale, ink)?],
            Action::QuickSettings,
        ));
        for (on, glyph, action) in [
            (
                status.privacy.microphone,
                glyph::MICROPHONE,
                Action::Microphone,
            ),
            (status.privacy.camera, glyph::CAMERA, Action::Camera),
        ] {
            if on {
                items.push((vec![symbol(&[(glyph, 1.0)])?], action));
            }
        }
        if status.buttons.search {
            items.push((vec![symbol(&[(glyph::SEARCH, 1.0)])?], Action::Search));
        }
        if status.bluetooth_on {
            items.push((vec![symbol(&[(glyph::BLUETOOTH, 1.0)])?], Action::Bluetooth));
        }
        let network = match status.network {
            Network::Wifi { bars, has_internet } => {
                gfx.wifi_brush(bars, has_internet, scale, ink)?
            }
            Network::Ethernet => symbol(&[(glyph::ETHERNET, 1.0)])?,
            Network::Offline => symbol(&[(glyph::OFFLINE, 1.0)])?,
            Network::Airplane => symbol(&[(glyph::AIRPLANE, 1.0)])?,
        };
        items.push((vec![network], Action::Network));
        if let Some(volume) = status.volume {
            let speaker = if volume.muted {
                glyph::MUTE
            } else {
                glyph::VOLUME[usize::from(volume.level.min(3))]
            };
            items.push((vec![symbol(&[(speaker, 1.0)])?], Action::Sound));
        }
        if let Some(battery) = look.battery {
            let mut parts = Vec::new();
            if status.battery_percentage && !across {
                parts.push(gfx.text_brush(&format!("{}%", battery.percent), scale, false, ink)?);
            }
            parts.push(gfx.battery_brush(
                battery.percent,
                battery.charging,
                battery.saver,
                scale,
                ink,
            )?);
            items.push((parts, Action::Power));
        }
        // Peripheral batteries: the icon and its reading, under it on a side
        // strip. Laid after the tray (below).
        let mut extras: Vec<(Vec<LabelBrush>, Action)> = Vec::new();
        for device in look.accessories.into_iter().flatten().rev() {
            let value = device
                .percent
                .map_or_else(|| "—".to_owned(), |percent| format!("{percent}%"));
            let icon = match device.kind {
                super::AccessoryKind::Mouse => glyph::MOUSE,
                super::AccessoryKind::Headset => glyph::HEADSET,
            };
            let reading = if across {
                gfx.text_brush_sized(&value, scale, 10.0, false, ink)?
            } else {
                gfx.text_brush(&value, scale, false, ink)?
            };
            extras.push((
                vec![symbol(&[(icon, 1.0)])?, reading],
                Action::AccessoryIndicator,
            ));
        }
        // The system monitor: its two columns side by side across, its four
        // lines in a stack on a side strip.
        if let Some(lines) = &look.monitor {
            let parts = if across {
                vec![gfx.text_brush_sized(&lines.join("\n"), scale, MONITOR_FONT, false, ink)?]
            } else {
                vec![
                    gfx.text_brush_sized(
                        &format!("{}\n{}", lines[0], lines[1]),
                        scale,
                        MONITOR_FONT,
                        false,
                        ink,
                    )?,
                    gfx.text_brush_sized(
                        &format!("{}\n{}", lines[2], lines[3]),
                        scale,
                        MONITOR_FONT,
                        false,
                        ink,
                    )?,
                ]
            };
            extras.push((parts, Action::SystemMonitor));
        }
        if let Some(language) = &look.input {
            items.push((
                vec![gfx.input_brush(language, scale, ink)?],
                Action::InputLanguage,
            ));
        }
        // The tray: the hidden-icons arrow first, so that where there is no
        // room for every icon the arrow is still there to reach them.
        let arrow = match spec.edge {
            DockEdge::Bottom => glyph::CHEVRON_UP,
            DockEdge::Left => glyph::CHEVRON_RIGHT,
            DockEdge::Right => glyph::CHEVRON_LEFT,
        };
        items.push((vec![symbol(&[(arrow, 1.0)])?], Action::HiddenIcons));
        for icon in look.tray.icons().iter().rev() {
            let side = px(16.0);
            items.push((
                vec![LabelBrush {
                    brush: gfx.icon_brush(&icon.image, side as u32)?,
                    width: side,
                    height: side,
                }],
                Action::TrayIcon(icon.id),
            ));
        }
        // The island's two: the music player (the note, and across the
        // bottom the song) and each AI's usage (its logo and reading).
        if let Some(track) = &look.track {
            let mut parts = vec![symbol(&[(glyph::MUSIC, 1.0)])?];
            if !across {
                parts.push(gfx.text_brush_fitted(
                    super::island::track_title(track),
                    scale,
                    12.0,
                    false,
                    ink,
                    px(150.0),
                )?);
            }
            items.push((parts, Action::Music));
        }
        for (provider, usage, _) in super::island::island_providers(look) {
            let logo = match crate::usage::logo(provider) {
                Some(image) => {
                    let side = px(16.0);
                    LabelBrush {
                        brush: gfx.icon_brush(image, side as u32)?,
                        width: side,
                        height: side,
                    }
                }
                None => symbol(&[(glyph::USAGE, 1.0)])?,
            };
            let reading = gfx.text_brush_sized(
                &usage.compact_text(),
                scale,
                if across { 10.0 } else { 11.5 },
                true,
                ink,
            )?;
            items.push((vec![logo, reading], Action::Usage));
        }
        // Peripheral batteries and the system monitor.
        items.extend(extras);
        if status.buttons.task_view {
            items.push((vec![symbol(&[(glyph::TASK_VIEW, 1.0)])?], Action::TaskView));
        }
        if status.buttons.widgets {
            items.push((vec![symbol(&[(glyph::WIDGETS, 1.0)])?], Action::Widgets));
        }

        // Tray icons and the hidden-icons arrow share one capsule; every
        // other item has its own.
        let mut groups: Vec<Vec<(Vec<LabelBrush>, Action)>> = Vec::new();
        let tray = |action: Action| matches!(action, Action::TrayIcon(_) | Action::HiddenIcons);
        for item in items {
            match groups.last_mut() {
                Some(group) if tray(item.1) && group.first().is_some_and(|(_, a)| tray(*a)) => {
                    group.push(item);
                }
                _ => groups.push(vec![item]),
            }
        }

        // Each capsule, toward the start of the strip from `from` down to
        // `to` (along it), centred across it. Returns how many fit and where
        // the next would end.
        // A side strip's capsule widens for a wide item (the input
        // language), up to the strip; only past that is the item shrunk.
        let room = (if across { width } else { height }) - px(4.0) - px(12.0);
        let shrink = |part: &LabelBrush| {
            if across {
                (room / part.width).min(1.0)
            } else {
                1.0
            }
        };
        let item_size = |parts: &[LabelBrush]| -> f32 {
            if across {
                parts.iter().map(|part| part.height * shrink(part)).sum()
            } else {
                parts.iter().map(|part| part.width).sum::<f32>()
                    + px(6.0) * parts.len().saturating_sub(1) as f32
            }
        };
        let inner = px(10.0);
        let pad = px(9.0);
        let gap = px(CAPSULE_GAP);
        type Item = (Vec<LabelBrush>, Action);
        // How long a capsule of `group` is along the strip, and its content.
        let measure = |group: &[Item]| -> (f32, f32) {
            let content: f32 = group.iter().map(|(parts, _)| item_size(parts)).sum::<f32>()
                + inner * group.len().saturating_sub(1) as f32;
            // A lone icon sits in a circle.
            ((content + pad * 2.0).max(thick), content)
        };
        // Lays the groups and returns what did not fit, and where the next
        // would end. A group too long for what is left (the tray icons) is
        // split: as many of its items as fit, the rest go on.
        // A run of items: the group, and from which item to which.
        type Run = (usize, usize, usize);
        let mut lay = |runs: Vec<Run>, from: f32, to: f32| -> Result<(Vec<Run>, f32)> {
            let mut at = from;
            let mut queue = std::collections::VecDeque::from(runs);
            while let Some((g, first, end)) = queue.pop_front() {
                let whole = &groups[g][first..end];
                let mut group = whole;
                if at - measure(group).0 < to {
                    let fits = (1..group.len())
                        .rev()
                        .find(|&k| at - measure(&group[..k]).0 >= to)
                        .unwrap_or(0);
                    if fits == 0 {
                        queue.push_front((g, first, end));
                        return Ok((queue.into(), at));
                    }
                    group = &whole[..fits];
                    queue.push_front((g, first + fits, end));
                }
                let (size, content) = measure(group);
                let start = at - size;
                let widest = group
                    .iter()
                    .flat_map(|(parts, _)| parts.iter())
                    .map(|part| {
                        if across {
                            part.width * shrink(part)
                        } else {
                            part.height
                        }
                    })
                    .fold(0.0, f32::max);
                capsule(start, size, (widest + px(12.0)).max(thick))?;
                let mut next = start + (size - content) / 2.0;
                for (index, (parts, action)) in group.iter().enumerate() {
                    let begin = next;
                    for part in parts {
                        let k = shrink(part);
                        if across {
                            put(part, middle - part.width * k / 2.0, next, Some(room))?;
                            next += part.height * k;
                        } else {
                            put(part, next, middle - part.height / 2.0, None)?;
                            next += part.width + px(6.0);
                        }
                    }
                    if !across {
                        next -= px(6.0);
                    }
                    // Up to halfway to its neighbours, or the capsule's ends.
                    let low = if index == 0 {
                        start
                    } else {
                        begin - inner / 2.0
                    };
                    let high = if index + 1 == group.len() {
                        start + size
                    } else {
                        next + inner / 2.0
                    };
                    if *action != Action::AccessoryIndicator {
                        zones.push((
                            if across {
                                [0.0, low, width, high]
                            } else {
                                [low, 0.0, high, height]
                            },
                            *action,
                        ));
                    }
                    next += inner;
                }
                at = start - gap;
            }
            Ok((Vec::new(), at))
        };
        let length = if across { height } else { width };
        // From the far end toward the circle, as on the bar, along the whole
        // edge: the dock rests beside the strip, not on it.
        let all: Vec<Run> = groups
            .iter()
            .enumerate()
            .map(|(g, group)| (g, 0, group.len()))
            .collect();
        let (_, stop) = lay(all, length - px(SIDE_MARGIN), start_end + gap)?;
        let name_end = stop + gap;

        // The app's name, across only, in a capsule of its own in what is
        // left before the dock.
        if !across && !look.app_name.is_empty() {
            let left = start_end + gap;
            let room = (name_end - gap - left - pad * 2.0).min(px(220.0));
            if room > px(24.0) {
                let name = gfx.text_brush_fitted(&look.app_name, scale, 13.0, true, ink, room)?;
                capsule(left, name.width + pad * 2.0, thick)?;
                let visual = put(
                    &name,
                    left + pad,
                    (middle - name.height / 2.0 - px(NAME_LIFT)).round(),
                    None,
                )?;
                if look.dim_app {
                    visual.SetOpacity(0.55)?;
                }
            }
        }

        let surface = strip.root.Children()?;
        surface.RemoveAll()?;
        surface.InsertAtTop(&root)?;
        strip.root.SetSize(Vector2::new(width, height))?;
        strip.zones = zones;
        strip.capsules = capsules.take();
        strip.clip_to_capsules();
        Ok(())
    }

    /// A press at `(x, y)` on the strip whose window is `hwnd`: opens what
    /// the item opens, or says what the dock must open. `context` is a
    /// right-click, which only tray icons take.
    pub fn strip_press(
        &mut self,
        hwnd: isize,
        x: f32,
        y: f32,
        context: bool,
    ) -> Option<StripPress> {
        let strip = self
            .strips
            .iter()
            .find(|strip| strip.hwnd.0 as isize == hwnd)?;
        let (action, item) = strip.hit(x, y)?;
        let at = anchor(strip.spec.edge, strip.spec.rect, item);
        if context {
            if let (Action::TrayIcon(id), Some(tray)) = (action, &self.tray) {
                tray.invoke(id, true);
            }
            return None;
        }
        let origin = launcher::Origin {
            hwnd,
            x: at.x,
            y: at.y,
        };
        let placement = placement(strip.spec.edge);
        let panel = |island: Island| {
            Some(StripPress::Panel(PanelRequest {
                island,
                anchor: StripAnchor {
                    edge: strip.spec.edge,
                    strip: strip.spec.rect,
                    item,
                    inner: strip.spec.inner,
                    screen: strip.spec.screen,
                },
            }))
        };
        match action {
            Action::Music => return panel(Island::Music),
            Action::Usage => return panel(Island::Usage),
            // The bar's volume slider, as its speaker opens; without an
            // output device, Windows' sound page says why there is none.
            Action::Sound if self.status.volume.is_some() => return panel(Island::Volume),
            Action::Sound => launcher::open_sound_from(origin),
            Action::SystemMenu => {
                return Some(StripPress::SystemMenu {
                    button: item,
                    anchor: at,
                    placement,
                });
            }
            Action::InputLanguage => {
                return Some(StripPress::InputMenu {
                    anchor: at,
                    placement,
                });
            }
            Action::TrayIcon(id) => {
                if let Some(tray) = &self.tray {
                    tray.invoke(id, false);
                }
            }
            Action::AccessoryIndicator => {}
            Action::QuickSettings => launcher::open_quick_settings_from(origin),
            Action::Notifications => launcher::open_notifications_from(origin),
            Action::Clock => match &self.clock_target {
                Some(target) if launcher::open_from(target, origin).is_ok() => {}
                _ => launcher::open_notifications_from(origin),
            },
            Action::Power => {
                let _ = launcher::open_from("ms-settings:powersleep", origin);
            }
            Action::Network => launcher::open_network_list_from(origin),
            Action::Search => crate::search_worker::open(),
            Action::TaskView => launcher::open_task_view(),
            Action::Widgets => launcher::open_widgets(),
            Action::Bluetooth => {
                let _ = launcher::open_from("ms-settings:bluetooth", origin);
            }
            Action::SystemMonitor => {
                let _ = launcher::open_from("taskmgr.exe", origin);
            }
            Action::HiddenIcons => launcher::toggle_hidden_icons((at.x, at.y)),
            Action::Microphone => {
                let _ = launcher::open_from("ms-settings:privacy-microphone", origin);
            }
            Action::Camera => {
                let _ = launcher::open_from("ms-settings:privacy-webcam", origin);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_strip_shows_the_time_and_a_short_word_before_it() {
        assert_eq!(
            clock_lines("12월 12일 토 오전 1:16"),
            ("1:16".to_owned(), Some("오전".to_owned()))
        );
        assert_eq!(clock_lines("Sat 12 Dec 13:16"), ("13:16".to_owned(), None));
        assert_eq!(
            clock_lines("Sat 1:16 PM"),
            ("1:16".to_owned(), Some("PM".to_owned()))
        );
        assert_eq!(clock_lines(""), (String::new(), None));
    }

    #[test]
    fn a_panel_opens_past_the_dock_beside_its_item_on_screen() {
        let screen = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        let right = StripAnchor {
            edge: DockEdge::Right,
            strip: RECT {
                left: 2502,
                ..screen
            },
            item: RECT {
                left: 2502,
                top: 700,
                right: 2560,
                bottom: 740,
            },
            inner: 2400,
            screen,
        };
        // A 400 px panel at 100..500 in the window, 43 down it, 300 tall:
        // its right side 8 px left of the dock, level with the item.
        assert_eq!(
            panel_origin(right, (100.0, 500.0), 43.0, 300.0, 8.0),
            (2400 - 8 - 400 - 100, 700 - 43)
        );
        // Low on the screen it rises to stay on it.
        let low = StripAnchor {
            item: RECT {
                top: 1400,
                bottom: 1440,
                ..right.item
            },
            ..right
        };
        assert_eq!(
            panel_origin(low, (100.0, 500.0), 43.0, 300.0, 8.0).1,
            1440 - 8 - 300 - 43
        );
        // Across the bottom: above the dock, centred on the item.
        let bottom = StripAnchor {
            edge: DockEdge::Bottom,
            strip: RECT {
                top: 1382,
                ..screen
            },
            item: RECT {
                left: 1000,
                top: 1382,
                right: 1040,
                bottom: 1440,
            },
            inner: 1280,
            screen,
        };
        assert_eq!(
            panel_origin(bottom, (100.0, 500.0), 43.0, 300.0, 8.0),
            (1020 - 200 - 100, 1280 - 8 - 300 - 43)
        );
    }

    #[test]
    fn menus_hang_off_the_strip_toward_the_screen() {
        let item = RECT {
            left: 100,
            top: 500,
            right: 140,
            bottom: 540,
        };
        let bottom = RECT {
            left: 0,
            top: 1380,
            right: 2560,
            bottom: 1440,
        };
        assert_eq!(
            anchor(DockEdge::Bottom, bottom, item),
            POINT { x: 120, y: 1380 }
        );
        let left = RECT {
            left: 0,
            top: 0,
            right: 70,
            bottom: 1440,
        };
        assert_eq!(anchor(DockEdge::Left, left, item), POINT { x: 70, y: 520 });
        let right = RECT {
            left: 2490,
            ..bottom
        };
        assert_eq!(
            anchor(DockEdge::Right, right, item),
            POINT { x: 2490, y: 520 }
        );
    }
}
