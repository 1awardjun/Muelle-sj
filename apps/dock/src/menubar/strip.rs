//! Muelle-sj: the menu bar on the dock's line ("Menu bar with the dock").
//!
//! On a display whose dock is on the bottom, left or right edge, the bar's
//! items can sit on the dock's edge instead of across the top: a strip as
//! thick as the dock and its gaps, with the dock in its middle, the circle
//! (and the app's name, across) before it and the status items after it.
//! A side strip stacks them, centred in its column.
//!
//! The strip draws what the primary bar reads (its `Look`), so it reads
//! nothing itself. Its items open what the bar's open, except the bar's own
//! popups (the volume slider, the music and usage islands), which hang
//! under a bar at the top: the speaker opens Windows' quick settings here.
//! It sits just under the dock's windows, so the dock stays on top of it.

use anyhow::Result;
use muelle_config::MenuBarIcon;
use muelle_core::frame::DockEdge;
use muelle_shell::{launcher, status::Network, system};
use windows::{
    UI::Composition::{ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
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
    appearance,
    gfx::{Gfx, Ink, LabelBrush},
    menu::Placement,
    scene::Theme,
};

use super::{
    Action, CIRCLE_GAP, HIT_SLOP, ITEM_GAP, Look, MenuBar, SIDE_MARGIN, glyph, icon_side,
    render::NAME_LIFT,
};

/// Room kept free on each side of the dock, in logical pixels: the dock's
/// own hover area reaches a little past it.
const DOCK_CLEARANCE: f32 = 20.0;
/// Between stacked items of a side strip, in logical pixels.
const STACK_GAP: f32 = 12.0;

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
    pub scale: f32,
    /// Shown while the dock on this display is.
    pub visible: bool,
    /// The dock's two windows on this display (drawing and input), for the
    /// strip to stay under both.
    pub below: Option<(isize, isize)>,
}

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
}

/// Whether a strip shows, where, and under which dock windows.
type Placed = (bool, RECT, Option<(isize, isize)>);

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
        })
    }

    /// Puts the window where the spec says, under the dock, shown or not.
    fn place(&mut self) -> Result<()> {
        let spec = self.spec;
        let state = (spec.visible, spec.rect, spec.below);
        if self.shown == Some(state) {
            return Ok(());
        }
        self.shown = Some(state);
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
        // The dock along the strip, in window pixels, kept clear.
        let clear = px(DOCK_CLEARANCE);
        let (dock_start, dock_end) = if across {
            (
                (spec.dock.0 - spec.rect.top) as f32 - clear,
                (spec.dock.1 - spec.rect.top) as f32 + clear,
            )
        } else {
            (
                (spec.dock.0 - spec.rect.left) as f32 - clear,
                (spec.dock.1 - spec.rect.left) as f32 + clear,
            )
        };
        let ink = if look.light { Ink::Dark } else { Ink::Light };
        let root = c.CreateContainerVisual()?;
        root.SetSize(Vector2::new(width, height))?;
        let layers = root.Children()?;
        let fills = Theme::for_bar(appearance::Look {
            material: look.material,
            light: look.light,
            glass: look.glass,
        })
        .fills(gfx)?;
        for brush in &fills {
            let fill = c.CreateSpriteVisual()?;
            fill.SetSize(Vector2::new(width, height))?;
            fill.SetBrush(brush)?;
            layers.InsertAtTop(&fill)?;
        }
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
            let icon = self.menu_icon(gfx, look, shown, side, false, false)?;
            let (left, top) = if across {
                (((width - side) / 2.0).round(), start_end)
            } else {
                (start_end, ((height - side) / 2.0).round())
            };
            icon.SetOffset(Vector3::new(left, top, 0.0))?;
            layers.InsertAtTop(&icon)?;
            if look.widgets.circle_menu {
                zones.push((
                    if across {
                        [0.0, 0.0, width, top + side + slop]
                    } else {
                        [0.0, 0.0, left + side + slop, height]
                    },
                    Action::SystemMenu,
                ));
            }
            start_end += side;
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
        if let Some(language) = &look.input {
            items.push((
                vec![gfx.input_brush(language, scale, ink)?],
                Action::InputLanguage,
            ));
        }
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
        items.push((
            vec![symbol(&[(glyph::HIDDEN_ICONS, 1.0)])?],
            Action::HiddenIcons,
        ));
        if status.buttons.task_view {
            items.push((vec![symbol(&[(glyph::TASK_VIEW, 1.0)])?], Action::TaskView));
        }
        if status.buttons.widgets {
            items.push((vec![symbol(&[(glyph::WIDGETS, 1.0)])?], Action::Widgets));
        }

        // Lays items one after another toward the start of the strip, from
        // `from` down to `to` (along it): across the strip each is centred.
        // Returns how many fit and where the next would end.
        let room = width - px(8.0);
        let shrink = |part: &LabelBrush| {
            if across {
                (room / part.width).min(1.0)
            } else {
                1.0
            }
        };
        let gap = px(if across { STACK_GAP } else { ITEM_GAP });
        let mut lay =
            |group: &[(Vec<LabelBrush>, Action)], from: f32, to: f32| -> Result<(usize, f32)> {
                let mut at = from;
                for (count, (parts, action)) in group.iter().enumerate() {
                    let size: f32 = if across {
                        parts.iter().map(|part| part.height * shrink(part)).sum()
                    } else {
                        parts.iter().map(|part| part.width).sum::<f32>()
                            + px(6.0) * parts.len().saturating_sub(1) as f32
                    };
                    let start = at - size;
                    if start < to {
                        return Ok((count, at));
                    }
                    let mut next = start;
                    for part in parts {
                        let k = shrink(part);
                        if across {
                            put(
                                part,
                                ((width - part.width * k) / 2.0).round(),
                                next,
                                Some(room),
                            )?;
                            next += part.height * k;
                        } else {
                            put(part, next, ((height - part.height) / 2.0).round(), None)?;
                            next += part.width + px(6.0);
                        }
                    }
                    if *action != Action::AccessoryIndicator {
                        zones.push((
                            if across {
                                [0.0, start - slop / 2.0, width, at + slop / 2.0]
                            } else {
                                [start - slop, 0.0, at + slop, height]
                            },
                            *action,
                        ));
                    }
                    at = start - gap;
                }
                Ok((group.len(), at))
            };
        let length = if across { height } else { width };
        // From the far end in to the dock, as on the bar; what does not fit
        // goes on the other side of the dock, from it outward.
        let (fitted, _) = lay(&items, length - px(SIDE_MARGIN), dock_end)?;
        let mut name_end = dock_start - gap;
        if fitted < items.len() {
            let floor = start_end + gap;
            let (_, stop) = lay(&items[fitted..], dock_start, floor)?;
            name_end = stop;
        }

        // The app's name, across only, in what is left before the dock.
        if !across && !look.app_name.is_empty() {
            let left = start_end
                + if look.widgets.circle {
                    px(CIRCLE_GAP)
                } else {
                    0.0
                };
            let room = (name_end - left).min(px(220.0));
            if room > px(24.0) {
                let name = gfx.text_brush_fitted(&look.app_name, scale, 13.0, true, ink, room)?;
                let visual = put(
                    &name,
                    left,
                    ((height - name.height) / 2.0 - px(NAME_LIFT)).round(),
                    None,
                )?;
                if look.dim_app {
                    visual.SetOpacity(0.45)?;
                }
            }
        }

        let surface = strip.root.Children()?;
        surface.RemoveAll()?;
        surface.InsertAtTop(&root)?;
        strip.root.SetSize(Vector2::new(width, height))?;
        strip.zones = zones;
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
        match action {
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
            Action::QuickSettings | Action::Sound => launcher::open_quick_settings_from(origin),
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
