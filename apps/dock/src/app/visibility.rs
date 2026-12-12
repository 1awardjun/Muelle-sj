//! Monitor edges, intelligent hiding, fullscreen and reveal behavior.

use std::time::Instant;

use anyhow::Result;
use muelle_config::DockPosition;
use muelle_core::{frame::DockEdge, layout::Rect, spring::Spring};
use muelle_shell::{
    appbar::ABN_FULLSCREENAPP,
    system::{Monitor, monitor_at, monitor_rects, primary_monitor},
    taskbar, tracker,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
            WindowsAndMessaging::{GetCursorPos, KillTimer, PostMessageW, SetTimer},
        },
    },
    core::BOOL,
};
use windows_future::AsyncActionCompletedHandler;

use crate::{
    edge_watch::{self, EdgeWatch, Reveal, Target as EdgeTarget},
    menubar::MenuBar,
};

use super::{
    App, DOCK_MOVED, EDGE_TIMER, FULLSCREEN_RECHECK_MS, FULLSCREEN_TIMER, HIDE_DELAY_MS,
    HIDE_TIMER, HOVER_OMEGA, millis,
};

/// Whether intelligent hiding keeps the dock away, from what is in front:
/// `Some(overlaps)` for an app the dock shows, which hides it when it reaches
/// into the dock. The desktop shows it. Anything else (Windows Search, the
/// notification center, quick settings, the notification area flyout, a
/// launcher such as Command Palette, mostly opened from the menu bar) comes
/// and goes over the app that stays, so it keeps the dock as it was instead
/// of bringing it up over that app.
fn smart_covered(app_overlap: Option<bool>, desktop: bool, was_hidden: bool) -> bool {
    match app_overlap {
        Some(overlaps) => overlaps,
        None if desktop => false,
        None => was_hidden,
    }
}

/// Whether the app in front, showing `front` of itself, keeps the `dock` on
/// `display` away: when it reaches into it, or when it is on another
/// display. Working there, the dock left here would only be in the way; it
/// comes to that display from its edge, like the automatically hidden dock.
fn app_overlap(display: RECT, dock: RECT, front: Option<RECT>) -> Option<bool> {
    match front {
        Some(rect) if !rects_overlap(display, rect) => Some(true),
        Some(rect) => Some(rects_overlap(dock, rect)),
        None => Some(false),
    }
}

/// Muelle-sj: what the window in front says about the dock on one display,
/// when there is a dock on every display.
#[derive(Clone, Copy)]
enum Front {
    /// A tracked app, showing this much of itself.
    App(Option<RECT>),
    /// The desktop, clicked at this point.
    Desktop(POINT),
    /// Anything else (a shell flyout, a launcher): it comes and goes over
    /// the apps, so it changes nothing, unless it is a Windows flyout
    /// showing over the dock (here), which the dock makes way for.
    Other(Option<RECT>),
}

/// Muelle-sj: whether intelligent hiding keeps away the `dock` on `screen`.
/// The app in front decides when it is on that display. When the user
/// works on another display, the dock stays away while any app window there
/// reaches into it (`under`): clicking a window or the desktop elsewhere
/// used to bring this dock back over an app still covering it.
fn display_covered(
    screen: RECT,
    dock: RECT,
    front: Front,
    under: Option<bool>,
    was_hidden: bool,
) -> bool {
    match front {
        Front::App(Some(rect)) if rects_overlap(screen, rect) => rects_overlap(dock, rect),
        Front::Desktop(point) if point_in(screen, point) => false,
        // The clock's notification center or quick settings opened from the
        // menu bar beside the dock lands on the dock: it steps aside.
        Front::Other(Some(flyout)) if rects_overlap(dock, flyout) => true,
        // Over an app still covering the dock, it stays away; once the
        // flyout that pushed it away closes, nothing keeps it there.
        Front::Other(_) => was_hidden && under.unwrap_or(true),
        _ => under.unwrap_or(false),
    }
}

fn point_in(rect: RECT, point: POINT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

/// The display the dock was brought to, if it is still connected exactly as
/// it was. Unplugged, turned off by Windows+P ("PC screen only") or moved in
/// the arrangement, it is forgotten: the dock goes back to the primary display
/// instead of jumping to it again, or to whatever display now covers its old
/// place, when displays change.
pub(super) fn remembered_display(remembered: Option<RECT>, monitors: &[RECT]) -> Option<RECT> {
    remembered.filter(|screen| monitors.contains(screen))
}

pub(super) fn dock_edge(position: DockPosition) -> DockEdge {
    match position {
        DockPosition::Bottom => DockEdge::Bottom,
        DockPosition::Left => DockEdge::Left,
        DockPosition::Right => DockEdge::Right,
    }
}

/// Muelle-sj: the screen of every connected display with an edge of its own.
/// Nothing to look up while no display has one.
pub(super) fn display_edges(config: &muelle_config::Config) -> Vec<(RECT, DockEdge)> {
    if config.dock_position_by_display.is_empty() {
        return Vec::new();
    }
    edges_for_displays(
        config,
        muelle_shell::system::displays::connected()
            .iter()
            .map(|display| (display.id.as_str(), display.monitor.screen)),
    )
}

/// The identity match is case-insensitive, as for `dockMonitor`.
fn edges_for_displays<'a>(
    config: &muelle_config::Config,
    displays: impl IntoIterator<Item = (&'a str, RECT)>,
) -> Vec<(RECT, DockEdge)> {
    displays
        .into_iter()
        .filter_map(|(id, screen)| {
            config
                .dock_position_by_display
                .iter()
                .find(|(chosen, _)| chosen.eq_ignore_ascii_case(id))
                .map(|(_, &position)| (screen, dock_edge(position)))
        })
        .collect()
}

/// Muelle-sj: the screens of the connected displays whose menu bar the user
/// turned off. Nothing to look up while there are none.
pub(super) fn menu_bar_off_screens(config: &muelle_config::Config) -> Vec<RECT> {
    if config.menu_bar_off_displays.is_empty() {
        return Vec::new();
    }
    off_screens(
        config,
        muelle_shell::system::displays::connected()
            .iter()
            .map(|display| (display.id.as_str(), display.monitor.screen)),
    )
}

fn off_screens<'a>(
    config: &muelle_config::Config,
    displays: impl IntoIterator<Item = (&'a str, RECT)>,
) -> Vec<RECT> {
    displays
        .into_iter()
        .filter(|(id, _)| config.menu_bar_off_on(id))
        .map(|(_, screen)| screen)
        .collect()
}

/// Whether the menu bar on `display` is dimmed: the bar of a display other
/// than the one in use (`followed`), as on macOS.
pub(super) fn menu_bar_dimmed_on(followed: Option<RECT>, display: RECT) -> bool {
    followed.is_some_and(|followed| followed != display)
}

pub(super) fn rects_overlap(a: RECT, b: RECT) -> bool {
    a.left < a.right
        && a.top < a.bottom
        && b.left < b.right
        && b.top < b.bottom
        && a.left < b.right
        && b.left < a.right
        && a.top < b.bottom
        && b.top < a.bottom
}

impl App {
    pub(super) fn hide_if_unused(&mut self) -> Result<()> {
        // Muelle-sj: the docks on the other displays decide for themselves.
        self.hide_idle_mirrors()?;
        // One decision for timer, settings and overlap changes. Automatic
        // hiding wins; intelligent hiding matters only in its absence.
        let hidden = self.config.auto_hide || (self.config.smart_hide && self.smart_hidden);
        if hidden && let Some(until) = self.peek_until {
            // Out for an app asking for attention: hide once its bounce is
            // over. Other paths can re-arm the timer sooner; it waits again.
            let left = until.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                // SAFETY: Existing hide timer on the dock input window.
                unsafe {
                    SetTimer(
                        Some(self.input),
                        HIDE_TIMER,
                        millis(left) + HIDE_DELAY_MS,
                        None,
                    );
                }
                return Ok(());
            }
            self.peek_until = None;
        }
        if hidden
            && (self.mascot.is_some()
                || self.weather_holds_open()
                || self.clock_holds_open()
                || self.menu_open
                || self.press.is_some()
                || self.drag_over
                || self.hovering
                || self.drag.is_some()
                || self.switching
                || self.preview.is_some()
                || self.group_view.is_some())
        {
            return Ok(());
        }
        if !hidden {
            // A queued hide must not survive returning to the desktop or
            // disabling a policy. Other interactions keep their own timers.
            unsafe {
                let _ = KillTimer(Some(self.input), HIDE_TIMER);
            }
        }
        let target = if hidden { 1.0 } else { 0.0 };
        if self.slide.target == target {
            return Ok(());
        }
        self.slide.target = target;
        self.last_frame = Instant::now();
        self.place_windows()
    }

    /// Brings a hidden dock out for `seconds`, while an app's icon bounces
    /// for attention, then lets it hide again. Not over a full-screen app or
    /// during Alt+Tab, and only on its own display: it does not move.
    pub(super) fn peek_for_attention(&mut self, seconds: f32) -> Result<()> {
        let shows = self.slide.target == 0.0;
        if !self.config.hides_automatically() || shows || self.fullscreen || self.switching {
            return Ok(());
        }
        let peek = std::time::Duration::from_secs_f32(seconds);
        self.peek_until = Some(Instant::now() + peek);
        self.slide.target = 0.0;
        self.last_frame = Instant::now();
        // SAFETY: Existing hide timer on the dock input window.
        unsafe {
            SetTimer(
                Some(self.input),
                HIDE_TIMER,
                millis(peek) + HIDE_DELAY_MS,
                None,
            );
        }
        self.place_windows()?;
        self.render()
    }

    /// The screen edge chosen in Settings for every display without its own.
    pub(super) fn position(&self) -> DockEdge {
        dock_edge(self.config.dock_position)
    }

    /// Muelle-sj: the edge of the dock on `screen`, which may differ per
    /// display (`dockPositionByDisplay`).
    pub(super) fn position_on(&self, screen: RECT) -> DockEdge {
        self.display_edges
            .iter()
            .find(|(rect, _)| *rect == screen)
            .map_or_else(|| self.position(), |&(_, edge)| edge)
    }

    /// Looks up the connected displays again, after a settings change or a
    /// display change, for `position_on`.
    pub(super) fn refresh_display_edges(&mut self) {
        self.display_edges = display_edges(&self.config);
        self.menu_bar_off = self.menu_bar_off_now();
    }

    /// Muelle-sj: the screens that show no menu bar across the top: those
    /// the user turned it off on and, with "Menu bar with the dock", those
    /// with a dock, where it sits on the dock's line instead.
    pub(super) fn menu_bar_off_now(&self) -> Vec<RECT> {
        let mut off = menu_bar_off_screens(&self.config);
        if self.config.menu_bar_with_dock {
            let docks: Vec<RECT> = if self.config.dock_all_displays {
                monitor_rects()
            } else {
                // Where the dock is drawn now, else where it goes.
                self.stage
                    .as_ref()
                    .map(|stage| stage.key.screen)
                    .or_else(|| self.dock_monitor().map(|monitor| monitor.screen))
                    .into_iter()
                    .collect()
            };
            for screen in docks {
                if !off.contains(&screen) {
                    off.push(screen);
                }
            }
        }
        off
    }

    /// Muelle-sj: whether the user turned the menu bar off on `screen`.
    pub(super) fn menu_bar_off_on(&self, screen: RECT) -> bool {
        self.menu_bar_off.contains(&screen)
    }

    /// How much of `screen`'s top the menu bar keeps, for a dock on a side
    /// edge to start below it. Zero on the bottom edge (not needed there),
    /// when the bar is off or hides itself, and on other displays (the bar
    /// is on the primary one).
    pub(super) fn menu_bar_inset(&self, screen: RECT, edge: DockEdge) -> i32 {
        if !edge.is_vertical() {
            return 0;
        }
        // From the settings, not the live bar: at startup the dock is placed
        // before the bar exists, and it must not move once the bar appears.
        if !self.config.menu_bar || self.config.menu_bar_auto_hide {
            return 0;
        }
        // With a copy of the bar on every display, each display has one.
        let display = if self.config.menu_bar_all_displays {
            monitor_at(POINT {
                x: screen.left + (screen.right - screen.left) / 2,
                y: screen.top + (screen.bottom - screen.top) / 2,
            })
        } else {
            primary_monitor()
        };
        display
            .filter(|display| display.screen == screen && !self.menu_bar_off_on(screen))
            .map_or(0, |display| MenuBar::strip_height(display.scale))
    }

    pub(super) fn dock_monitor(&self) -> Option<Monitor> {
        self.dock_display
            .filter(|_| self.config.hides_automatically() || self.config.dock_monitor.is_some())
            .and_then(|screen| {
                monitor_at(POINT {
                    x: screen.left + (screen.right - screen.left) / 2,
                    y: screen.top + (screen.bottom - screen.top) / 2,
                })
            })
            // The same display, not another one now at its place.
            .filter(|monitor| Some(monitor.screen) == self.dock_display)
            .or_else(primary_monitor)
    }

    /// Runs after a settings change and after the displays change (Windows+P,
    /// a monitor plugged in or out, a new arrangement).
    pub(super) fn apply_edge_settings(&mut self) {
        self.refresh_display_edges();
        if let Some(id) = &self.config.dock_monitor {
            let displays = muelle_shell::system::displays::connected();
            self.dock_display = muelle_shell::system::displays::selected(&displays, id)
                .or_else(primary_monitor)
                .map(|monitor| monitor.screen);
        }
        self.configure_edge_watcher(monitor_rects());
    }

    fn configure_edge_watcher(&mut self, monitors: Vec<RECT>) {
        // A display that is gone is no longer the one in use.
        self.followed_display = remembered_display(self.followed_display, &monitors);
        let remembered = remembered_display(self.dock_display, &monitors);
        if remembered != self.dock_display {
            muelle_shell::log::line(&format!(
                "pantallas: {}; el dock vuelve a la pantalla principal",
                monitors.len()
            ));
        }
        self.dock_display = remembered
            .filter(|_| self.config.hides_automatically() || self.config.dock_monitor.is_some());
        let screens = if self.config.hides_automatically() && !self.config.dock_all_displays {
            monitors
                .into_iter()
                .filter(|screen| {
                    self.config.dock_monitor.is_none() || Some(*screen) == self.dock_display
                })
                .collect()
        } else if self.config.hides_automatically() {
            // Muelle-sj: every display has its own dock to bring out.
            monitors
        } else {
            Vec::new()
        };
        // Even one display needs a reveal path independent of WM_MOUSEMOVE:
        // the desktop can cover the input strip. Reuse the shared edge observer
        // to raise our own windows on dwell, without activating another window.
        let watch_dock = !screens.is_empty();
        let screens = screens
            .into_iter()
            .map(|screen| (screen, self.position_on(screen)))
            .collect();
        edge_watch::set_dock_monitors(screens);
        // Both hiding modes of the menu bar reveal it at the top edge; the
        // intelligent one while a window covers it (issue #61).
        let enabled = watch_dock
            || (self.menubar.is_some()
                && (self.config.menu_bar_auto_hide || self.config.menu_bar_smart_hide));
        if enabled && self.edge_watch.is_none() {
            self.edge_watch = EdgeWatch::start(self.visual)
                .inspect_err(|error| {
                    muelle_shell::log::line(&format!("bordes de pantalla: {error:#}"))
                })
                .ok();
        } else if !enabled && self.edge_watch.take().is_some() {
            // SAFETY: This timer belongs to our UI thread.
            unsafe {
                let _ = KillTimer(Some(self.visual), EDGE_TIMER);
            }
        }
    }

    pub(super) fn edge_changed(&mut self) -> Result<()> {
        // Explorer can recreate a secondary taskbar while the dock is running.
        // Check on monitor entry so it is transparent before the edge dwell.
        if self.config.hides_automatically()
            && self.taskbar_worker.is_none()
            && taskbar::needs_visibility_repair()
        {
            self.request_taskbar(false)?;
        }
        let (target, wait) = edge_watch::pending();
        let on_dock_edge = matches!(target, Some(EdgeTarget::Dock(screen))
            if self.stage.as_ref().is_some_and(|stage| stage.key.screen == screen));
        self.mirror_edges_left(match target {
            Some(EdgeTarget::Dock(screen)) => Some(screen),
            _ => None,
        });
        self.arm_edge_timer(wait);
        if !on_dock_edge
            && self.config.hides_automatically()
            && !self.hovering
            && self.slide.target == 0.0
        {
            // SAFETY: Existing hide timer on the dock input window.
            unsafe {
                SetTimer(Some(self.input), HIDE_TIMER, HIDE_DELAY_MS, None);
            }
        }
        Ok(())
    }

    pub(super) fn arm_edge_timer(&self, wait: Option<std::time::Duration>) {
        // SAFETY: One-shot timer on the window receiving edge notifications.
        unsafe {
            let _ = KillTimer(Some(self.visual), EDGE_TIMER);
            if let Some(wait) = wait {
                SetTimer(Some(self.visual), EDGE_TIMER, millis(wait).max(1), None);
            }
        }
    }

    pub(super) fn edge_rested(&mut self) -> Result<()> {
        self.arm_edge_timer(None);
        if self.edge_watch.is_none() {
            return Ok(());
        }
        let mut point = POINT::default();
        // SAFETY: Valid output for this call.
        unsafe { GetCursorPos(&mut point)? };
        match edge_watch::poll(point) {
            Reveal::Wait(wait) => self.arm_edge_timer(Some(wait)),
            Reveal::Ready(EdgeTarget::MenuBar(id)) => {
                if let Some(bar) = self.menubar.as_mut().and_then(|bar| bar.bar_mut(id)) {
                    bar.edge_rested(&self.gfx, point)?;
                }
                if let Some(bar) = &mut self.menubar {
                    bar.sync_music_meter();
                }
            }
            // Muelle-sj: with a dock on every display, each comes out on its
            // own display; the primary one does not move there.
            Reveal::Ready(EdgeTarget::Dock(screen))
                if self.config.dock_all_displays
                    && self
                        .stage
                        .as_ref()
                        .is_some_and(|stage| stage.key.screen != screen) =>
            {
                self.reveal_dock_mirror(point, screen)?;
                self.render_dock_mirrors()?;
            }
            Reveal::Ready(EdgeTarget::Dock(screen)) => self.reveal_dock(point, screen)?,
            Reveal::Idle => self.edge_changed()?,
        }
        Ok(())
    }

    pub(super) fn reveal_dock(&mut self, point: POINT, screen: RECT) -> Result<()> {
        // SAFETY: Read-only mouse button state.
        let mouse_down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .into_iter()
            .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 });
        // Why the dock stays away, if it does.
        let refused = if self.config.dock_monitor.is_some() && self.dock_display != Some(screen) {
            Some("pantalla no seleccionada")
        } else if !self.config.hides_automatically() {
            Some("no se oculta")
        } else if self.hovering {
            Some("puntero sobre el dock")
        } else if self.menu_open || self.press.is_some() || self.drag_over || self.drag.is_some() {
            Some("menú o arrastre en curso")
        } else if self.switching {
            Some("Alt+Tab")
        } else if !self.flights.is_empty() {
            Some("animación de ventana")
        } else if mouse_down {
            Some("botón del ratón pulsado")
        } else if monitor_at(point).is_none_or(|monitor| monitor.screen != screen) {
            Some("el puntero ya no está en esa pantalla")
        } else if tracker::screen_is_fullscreen(screen) {
            Some("pantalla completa")
        } else {
            None
        };
        if let Some(reason) = refused {
            // Only for another display, where nothing else shows why the
            // dock did not come: one line per rest of the pointer.
            if self
                .stage
                .as_ref()
                .is_some_and(|stage| stage.key.screen != screen)
            {
                muelle_shell::log::line(&format!(
                    "el dock no pasa a la pantalla {},{}: {reason} (al frente: {})",
                    screen.left,
                    screen.top,
                    tracker::foreground_class()
                ));
            }
            return Ok(());
        }
        let switched = self
            .stage
            .as_ref()
            .is_none_or(|stage| stage.key.screen != screen);
        if switched {
            // Everything tied to the display it leaves. Windows tells the
            // dock of the new scale during the move, while it is busy here.
            self.close_preview();
            self.stop_mascot();
            self.weather_environment_changed(true);
            self.dock_display = Some(screen);
            muelle_shell::log::line(&format!(
                "el dock pasa a la pantalla {},{} {}x{}",
                screen.left,
                screen.top,
                screen.right - screen.left,
                screen.bottom - screen.top
            ));
            self.amount = Spring::at(0.0, HOVER_OMEGA);
            self.slide = Spring::at(1.0, self.config.dock_auto_hide_speed.omega());
            self.fullscreen = false;
            // Windows moves the window at once but shows its new content a
            // few frames later: meanwhile the old dock, at the other
            // display's scale, flashed at the new place before sliding in.
            // Keep the window out of view until the new content is there.
            self.set_moving(true);
            if let Err(error) = self
                .refresh_dock()
                .and_then(|()| self.on_commit(DOCK_MOVED))
            {
                self.set_moving(false);
                return Err(error);
            }
            // Intelligent hiding now judges the app in front from here.
            self.update_smart_hiding()?;
        }
        if self
            .stage
            .as_ref()
            .is_some_and(|stage| stage.spans_reveal(point))
        {
            return self.on_mouse_move();
        }
        self.slide.target = 0.0;
        self.last_frame = Instant::now();
        // SAFETY: Leaving the edge or entering the dock re-arms the hide
        // delay. Cancel any delay left over from the previous monitor.
        unsafe {
            let _ = KillTimer(Some(self.input), HIDE_TIMER);
        }
        self.place_windows()?;
        self.render()
    }

    /// The display of the window in front, when it is one of the user's.
    fn focused_display(&self) -> Option<RECT> {
        let front = tracker::foreground_window();
        self.windows
            .iter()
            .any(|window| window.hwnd == front)
            .then(|| tracker::visible_rect(front))
            .flatten()
            .and_then(|rect| {
                monitor_at(POINT {
                    x: rect.left + (rect.right - rect.left) / 2,
                    y: rect.top + (rect.bottom - rect.top) / 2,
                })
            })
            .map(|monitor| monitor.screen)
    }

    /// With "dim the menu bar on other displays": notes the display of the
    /// window in front; `update_fullscreen` dims the bars of the others. The
    /// desktop or a tool window in front keeps the last one.
    pub(super) fn follow_focus(&mut self) {
        self.followed_display = if self.config.menu_bar_dim_inactive {
            self.focused_display().or(self.followed_display)
        } else {
            None
        };
    }

    /// Keeps the dock's window out of view, or shows it again. Cloaking
    /// leaves the window where it is and still taking the pointer.
    pub(super) fn set_moving(&mut self, moving: bool) {
        if self.moving_since.is_some() == moving {
            return;
        }
        self.moving_since = moving.then(Instant::now);
        let cloak = BOOL::from(moving);
        // SAFETY: Our own window; the value outlives the call.
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.visual,
                DWMWA_CLOAK,
                (&raw const cloak).cast(),
                size_of::<BOOL>() as u32,
            );
        }
    }

    /// Posts `message` to the dock once the compositor has taken everything
    /// changed so far.
    pub(super) fn on_commit(&self, message: u32) -> Result<()> {
        let input = self.input.0 as isize;
        self.gfx.compositor.RequestCommitAsync()?.SetCompleted(
            &AsyncActionCompletedHandler::new(move |_, _| {
                // SAFETY: Only a message with no data is posted to our window.
                unsafe {
                    let _ =
                        PostMessageW(Some(HWND(input as *mut _)), message, WPARAM(0), LPARAM(0));
                }
                Ok(())
            }),
        )?;
        Ok(())
    }

    pub(super) fn update_smart_hiding(&mut self) -> Result<()> {
        // Paused under automatic hiding: no competing overlap controller and
        // no native geometry query for a policy that cannot affect visibility.
        let covered = !self.config.auto_hide
            && self.config.smart_hide
            && self.stage.as_ref().is_some_and(|stage| {
                let front = tracker::foreground_window();
                let dock = stage.screen_rect(Rect {
                    x: 0.0,
                    y: 0.0,
                    width: stage.layout.width,
                    height: stage.layout.height,
                });
                // What shows of it: its invisible resize borders reaching
                // into the dock must not hide it.
                let front_rect = tracker::visible_rect(front);
                if self.config.dock_all_displays {
                    // Muelle-sj: with a dock on every display, what is on
                    // top on this display decides.
                    return display_covered(
                        stage.key.screen,
                        dock,
                        self.smart_front(),
                        Some(self.app_over(dock)),
                        self.smart_hidden,
                    );
                }
                let app_overlap = self
                    .windows
                    .iter()
                    .any(|window| window.hwnd == front)
                    .then(|| app_overlap(stage.key.screen, dock, front_rect))
                    .flatten();
                smart_covered(
                    app_overlap,
                    tracker::is_wallpaper(HWND(front as *mut _)),
                    self.smart_hidden,
                )
            });
        let mirrors_changed = self.update_mirror_smart_hiding();
        if covered != self.smart_hidden {
            self.smart_hidden = covered;
            self.hide_if_unused()?;
            self.render()?;
        } else if mirrors_changed {
            self.hide_idle_mirrors()?;
            self.render_dock_mirrors()?;
        }
        Ok(())
    }

    /// Muelle-sj: the window in front, as intelligent hiding reads it.
    fn smart_front(&self) -> Front {
        let front = tracker::foreground_window();
        if self.windows.iter().any(|window| window.hwnd == front) {
            Front::App(tracker::visible_rect(front))
        } else if tracker::is_wallpaper(HWND(front as *mut _)) {
            let mut point = POINT::default();
            // SAFETY: Writes the cursor position to a stack value.
            let _ = unsafe { GetCursorPos(&mut point) };
            Front::Desktop(point)
        } else {
            Front::Other(tracker::shell_flyout_rect(front))
        }
    }

    /// Muelle-sj: whether any app window on screen reaches into `dock`.
    fn app_over(&self, dock: RECT) -> bool {
        tracker::windows_front_to_back()
            .into_iter()
            .filter(|hwnd| self.windows.iter().any(|window| window.hwnd == *hwnd))
            .filter_map(tracker::visible_rect)
            .any(|rect| rects_overlap(dock, rect))
    }

    /// Muelle-sj: intelligent hiding for the docks on the other displays,
    /// each judged against the app in front on its own display. Returns
    /// whether any of them changed.
    fn update_mirror_smart_hiding(&mut self) -> bool {
        if self.dock_mirrors.is_empty() {
            return false;
        }
        let judged = !self.config.auto_hide && self.config.smart_hide;
        let front = if judged {
            self.smart_front()
        } else {
            Front::Other(None)
        };
        let docks: Vec<Option<RECT>> = self
            .dock_mirrors
            .iter()
            .map(|mirror| {
                mirror.stage.as_ref().map(|stage| {
                    stage.screen_rect(Rect {
                        x: 0.0,
                        y: 0.0,
                        width: stage.layout.width,
                        height: stage.layout.height,
                    })
                })
            })
            .collect();
        let under: Vec<Option<bool>> = docks
            .iter()
            .map(|dock| dock.filter(|_| judged).map(|dock| self.app_over(dock)))
            .collect();
        let mut changed = false;
        for ((mirror, dock), under) in self.dock_mirrors.iter_mut().zip(docks).zip(under) {
            let covered = judged
                && dock.is_some_and(|dock| {
                    display_covered(mirror.screen, dock, front, under, mirror.smart_hidden)
                });
            if covered != mirror.smart_hidden {
                mirror.smart_hidden = covered;
                changed = true;
            }
        }
        changed
    }

    pub(super) fn update_fullscreen(&mut self) -> Result<()> {
        if self.flush_display_apps() {
            self.refresh()?;
            self.sync_preview()?;
        }
        // The window in front is where the user works: note where it is now.
        let front = tracker::foreground_window();
        if self.windows.iter().any(|window| window.hwnd == front) {
            self.remember_rect(front);
        }
        let Some(monitor) = primary_monitor() else {
            return Ok(());
        };
        let bar_fullscreen = tracker::screen_is_fullscreen(monitor.screen);
        let dock_mirror_fullscreen = self.update_dock_mirrors_fullscreen()?;
        let mut mirror_fullscreen = dock_mirror_fullscreen;
        let fullscreen = self.dock_monitor().map_or(bar_fullscreen, |dock| {
            if dock.screen == monitor.screen {
                bar_fullscreen
            } else {
                tracker::screen_is_fullscreen(dock.screen)
            }
        });
        if let Some(bar) = &mut self.menubar {
            // A lone bar has no other display's bar to tell it from.
            let followed = self
                .followed_display
                .filter(|_| bar.mirrors_mut().next().is_some());
            // An auxiliary bar failure must not strand a hidden dock.
            if let Err(error) = bar
                .set_dimmed(menu_bar_dimmed_on(followed, monitor.screen))
                .and_then(|()| bar.set_visible(!bar_fullscreen))
            {
                crate::recovery::graphics_error(&error);
                muelle_shell::log::line(&format!("visibilidad de la barra superior: {error:#}"));
            }
            // Runs when a window comes to the front and once it stops moving:
            // its title bar must not open, or be dropped, under the bar.
            for strip in bar.reserved_strips() {
                tracker::keep_below(front, strip);
            }
            // Intelligent hiding (issue #61): the same test as the dock's,
            // against the bar's strip.
            let covered = self.config.menu_bar_smart_hide
                && self.windows.iter().any(|window| window.hwnd == front)
                && tracker::visible_rect(front)
                    .is_some_and(|rect| rects_overlap(bar.bounds(), rect));
            if let Err(error) = bar.set_covered(&self.gfx, covered) {
                muelle_shell::log::line(&format!("ocultación inteligente de la barra: {error:#}"));
            }
            // The copies on the other displays, each for its own display.
            let front_rect = (self.config.menu_bar_smart_hide
                && self.windows.iter().any(|window| window.hwnd == front))
            .then(|| tracker::visible_rect(front))
            .flatten();
            for (display, mirror) in bar.mirrors_mut() {
                let full = tracker::screen_is_fullscreen(display);
                mirror_fullscreen |= full;
                let result = mirror
                    .set_dimmed(menu_bar_dimmed_on(followed, display))
                    .and_then(|()| mirror.set_visible(!full))
                    .and_then(|()| {
                        mirror.set_covered(
                            &self.gfx,
                            front_rect.is_some_and(|rect| rects_overlap(mirror.bounds(), rect)),
                        )
                    });
                if let Err(error) = result {
                    muelle_shell::log::line(&format!("barra superior en otra pantalla: {error:#}"));
                }
            }
            bar.sync_music_meter();
        }
        // Windows sometimes omits the shell event when a full-screen app
        // closes or switches desktops. Poll only while our UI is hidden.
        // SAFETY: `self.input` is a live window on this UI thread.
        unsafe {
            // Muelle-sj: also while only another display's dock is hidden,
            // with or without the menu bar.
            if fullscreen
                || dock_mirror_fullscreen
                || ((bar_fullscreen || mirror_fullscreen) && self.menubar.is_some())
            {
                SetTimer(
                    Some(self.input),
                    FULLSCREEN_TIMER,
                    FULLSCREEN_RECHECK_MS,
                    None,
                );
            }
        }
        if fullscreen != self.fullscreen {
            muelle_shell::log::line(&format!(
                "{} por pantalla completa (al frente: {})",
                if fullscreen { "se oculta" } else { "vuelve" },
                tracker::foreground_class()
            ));
            let previous = self.fullscreen;
            self.fullscreen = fullscreen;
            if fullscreen {
                self.stop_mascot();
                self.close_preview();
                self.close_group_view();
                self.hovering = false;
                self.amount = Spring::at(0.0, HOVER_OMEGA);
                self.press = None;
                self.drag = None;
                self.ghost = None;
                self.stop_drag_input();
            }
            if let Err(error) = self.place_windows() {
                self.fullscreen = previous;
                return Err(error);
            }
        }
        if !fullscreen && (!bar_fullscreen || self.menubar.is_none()) {
            // SAFETY: This UI thread owns the timer.
            unsafe {
                let _ = KillTimer(Some(self.input), FULLSCREEN_TIMER);
            }
        }
        self.update_smart_hiding()?;
        // Updating an app name can fail transiently; it must never prevent
        // the dock or bar from returning after full-screen mode.
        if let Err(error) = self.update_menu_bar_app() {
            eprintln!("muelle: nombre de la barra superior: {error:#}");
        }
        self.sync_companion();
        self.sync_weather();
        Ok(())
    }

    pub(super) fn on_appbar_notice(&mut self, notice: usize) -> Result<()> {
        match notice {
            // Windows notifications may be missing or unreliable, so use them
            // only as a signal to recheck the state.
            ABN_FULLSCREENAPP => self.update_fullscreen(),
            // The dock's own reservation can trigger this. The strip changes
            // only with the screen or dock size, already handled by `refresh`.
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
pub(in crate::app) mod tests;

#[cfg(test)]
mod display_tests {
    use super::*;

    /// Muelle-sj: a dock on the left of the left display hides for a window
    /// over it, not for one beside it or on another display.
    #[test]
    fn each_display_dock_hides_only_for_its_own_display() {
        let dock = RECT {
            left: -1912,
            top: 300,
            right: -1840,
            bottom: 800,
        };
        let over = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let beside = RECT {
            left: -1700,
            top: 100,
            right: -200,
            bottom: 900,
        };
        let elsewhere = RECT {
            left: 0,
            top: 0,
            right: 2048,
            bottom: 1112,
        };
        let left_display = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let covered = |front, top| display_covered(left_display, dock, front, top, false);
        // In front here: that app decides, whatever is under it.
        assert!(covered(Front::App(Some(over)), Some(false)));
        assert!(!covered(Front::App(Some(beside)), Some(true)));
        // In front on another display: any app here over the dock keeps it
        // away.
        assert!(!covered(Front::App(Some(elsewhere)), Some(false)));
        assert!(covered(Front::App(Some(elsewhere)), Some(true)));
        // The desktop clicked here shows the dock; elsewhere it does not.
        assert!(!covered(
            Front::Desktop(POINT { x: -900, y: 500 }),
            Some(true)
        ));
        assert!(covered(
            Front::Desktop(POINT { x: 900, y: 500 }),
            Some(true)
        ));
        // A flyout keeps the dock as it was, unless it lands on the dock.
        assert!(display_covered(
            left_display,
            dock,
            Front::Other(None),
            Some(true),
            true
        ));
        // Nothing under it any more: the flyout that pushed it away closed.
        assert!(!display_covered(
            left_display,
            dock,
            Front::Other(None),
            Some(false),
            true
        ));
        assert!(!covered(Front::Other(Some(beside)), Some(false)));
        assert!(covered(Front::Other(Some(over)), Some(false)));
        // Unlike the single dock, which leaves for the display in use.
        assert_eq!(app_overlap(over, dock, Some(elsewhere)), Some(true));
    }

    #[test]
    fn the_menu_bar_is_off_only_on_the_displays_turned_off() {
        let left = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let main = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        let mut config = muelle_config::Config::default();
        assert!(off_screens(&config, [("A", main), ("B", left)]).is_empty());
        config.menu_bar_off_displays.insert("b".into());
        assert_eq!(off_screens(&config, [("A", main), ("B", left)]), vec![left]);
    }

    #[test]
    fn displays_get_their_own_edge_by_identity_ignoring_case() {
        let screen = |left| RECT {
            left,
            top: 0,
            right: left + 1920,
            bottom: 1080,
        };
        let mut config = muelle_config::Config::default();
        config
            .dock_position_by_display
            .insert("MONITOR-A".into(), DockPosition::Right);
        config
            .dock_position_by_display
            .insert("monitor-b".into(), DockPosition::Left);
        let edges = edges_for_displays(
            &config,
            [
                ("monitor-a", screen(0)),
                ("Monitor-B", screen(-1920)),
                ("monitor-c", screen(1920)),
            ],
        );
        assert_eq!(
            edges,
            vec![
                (screen(0), DockEdge::Right),
                (screen(-1920), DockEdge::Left)
            ]
        );
    }

    #[test]
    fn a_display_that_is_gone_or_moved_is_forgotten() {
        let rect = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let laptop = rect(0, 0, 1920, 1080);
        let external = rect(1920, 0, 4480, 1440);
        // Still connected: the dock stays on it.
        assert_eq!(
            remembered_display(Some(external), &[laptop, external]),
            Some(external)
        );
        // Windows+P "PC screen only", or unplugged: back to the primary.
        assert_eq!(remembered_display(Some(external), &[laptop]), None);
        // Extended again later: the dock does not jump back by itself.
        // Rearranged to the left of the laptop: another place, forgotten.
        assert_eq!(
            remembered_display(Some(external), &[laptop, rect(-2560, 0, 0, 1440)]),
            None
        );
        assert_eq!(remembered_display(None, &[laptop, external]), None);
    }
}
