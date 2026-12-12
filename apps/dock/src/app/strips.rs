//! Muelle-sj: the menu bar on the dock's line ("Menu bar with the dock").
//!
//! Each dock (the primary one and those on the other displays) gets a strip
//! of the menu bar along its edge; see `menubar::strip`. The dock says where
//! (from its resting place) and when it shows (with the dock itself).

use muelle_core::{frame::DockEdge, layout::Rect};
use windows::Win32::Foundation::{HWND, RECT};

use crate::menubar::{StripPress, StripSpec};

use super::{App, Outside, Stage, with_app_then};

/// How thick the strip is across the screen's edge, in logical pixels: a
/// capsule and a little room either side. The dock rests this much further
/// in, beside it.
pub(super) const STRIP_BAND: u32 = 46;

/// Where the strip for the dock of `stage` goes.
fn spec_for(stage: &Stage, visible: bool, below: Option<(isize, isize)>) -> StripSpec {
    let body = stage.screen_rect(Rect {
        x: 0.0,
        y: 0.0,
        width: stage.layout.width,
        height: stage.layout.height,
    });
    let screen = stage.key.screen;
    let band = (STRIP_BAND as f32 * stage.scale).round() as i32;
    let rect = strip_place(stage.key.edge, screen, band);
    let dock = if stage.key.edge.is_vertical() {
        (body.top, body.bottom)
    } else {
        (body.left, body.right)
    };
    let inner = match stage.key.edge {
        DockEdge::Bottom => body.top,
        DockEdge::Left => body.right,
        DockEdge::Right => body.left,
    };
    StripSpec {
        screen,
        rect,
        edge: stage.key.edge,
        dock,
        inner,
        scale: stage.scale,
        visible,
        below,
        dimmed: false,
    }
}

/// The strip on `screen` along `edge`: the whole edge, `band` thick. The
/// dock rests inside it (see `dock_edge_gap_on`).
fn strip_place(edge: DockEdge, screen: RECT, band: i32) -> RECT {
    match edge {
        DockEdge::Bottom => RECT {
            top: screen.bottom - band,
            ..screen
        },
        DockEdge::Left => RECT {
            right: screen.left + band,
            ..screen
        },
        DockEdge::Right => RECT {
            left: screen.right - band,
            ..screen
        },
    }
}

impl App {
    /// Whether the dock on `screen` has a strip beside it: "Menu bar with
    /// the dock" on, and the bar shown on that display.
    pub(super) fn has_strip_on(&self, screen: RECT) -> bool {
        let config = &self.config;
        config.menu_bar
            && config.menu_bar_with_dock
            && !super::visibility::menu_bar_off_screens(config).contains(&screen)
            && (config.menu_bar_all_displays
                || muelle_shell::system::primary_monitor().map(|monitor| monitor.screen)
                    == Some(screen))
    }

    /// The dock's distance from the edge of `screen`, in logical pixels: the
    /// user's, plus the strip's thickness where a strip takes the edge.
    pub(super) fn dock_edge_gap_on(&self, screen: RECT) -> u32 {
        self.config.dock_edge_gap
            + if self.has_strip_on(screen) {
                STRIP_BAND
            } else {
                0
            }
    }

    /// The strips, one per dock, while "Menu bar with the dock" is on.
    fn strip_specs(&self) -> Vec<StripSpec> {
        if !self.config.menu_bar || !self.config.menu_bar_with_dock {
            return Vec::new();
        }
        let below = |visual: HWND, input: HWND| Some((visual.0 as isize, input.0 as isize));
        let mut specs = Vec::new();
        if let Some(stage) = &self.stage {
            let shown = self.slide.target == 0.0 && !self.fullscreen;
            specs.push(spec_for(stage, shown, below(self.visual, self.input)));
        }
        for mirror in &self.dock_mirrors {
            if let Some(stage) = &mirror.stage {
                let shown = mirror.slide.target == 0.0 && !mirror.fullscreen;
                specs.push(spec_for(stage, shown, below(mirror.visual, mirror.input)));
            }
        }
        // One per display: the first dock on it. Not on a display the user
        // turned the menu bar off on, and only on the primary display while
        // "Show on all displays" is off, as for the bar.
        let user_off = super::visibility::menu_bar_off_screens(&self.config);
        let primary = muelle_shell::system::primary_monitor().map(|monitor| monitor.screen);
        let all = self.config.menu_bar_all_displays;
        let mut seen = Vec::new();
        specs.retain(|spec| {
            let new = !seen.contains(&spec.screen);
            seen.push(spec.screen);
            new && !user_off.contains(&spec.screen) && (all || Some(spec.screen) == primary)
        });
        // Dimmed on the displays the user is not working on, if chosen.
        for spec in &mut specs {
            spec.dimmed = super::visibility::menu_bar_dimmed_on(self.followed_display, spec.screen);
        }
        specs
    }

    /// Makes, moves, shows or hides the strips to match the docks.
    pub(super) fn sync_menu_bar_strips(&mut self) {
        let specs = self.strip_specs();
        // A single dock that moved to another display takes the bar's place
        // there: the bar across the top comes back where it left.
        if self.config.menu_bar_with_dock
            && !self.config.dock_all_displays
            && specs
                .iter()
                .any(|spec| !self.menu_bar_off.contains(&spec.screen))
        {
            self.sync_menu_bar_displays();
        }
        let gfx = self.gfx.clone();
        if let Some(bar) = &mut self.menubar
            && let Err(error) = bar.set_strips(&gfx, &specs)
        {
            muelle_shell::log::line(&format!("barra superior junto al dock: {error:#}"));
        }
    }
}

/// A click on a strip, whose window is `hwnd`, at `x`, `y` (window pixels).
/// `context` is a right-click.
pub fn menu_bar_strip_pressed(hwnd: isize, x: f32, y: f32, context: bool) {
    with_app_then("barra superior junto al dock", |app| {
        let gfx = app.gfx.clone();
        let Some(bar) = &mut app.menubar else {
            return Ok(None);
        };
        let press = bar.strip_press(hwnd, x, y, context);
        // A panel's own item toggles it, and closes any other first.
        if let Some(StripPress::Panel(request)) = press {
            bar.toggle_strip_panel(&gfx, request)?;
            return Ok(None);
        }
        bar.dismiss_panels(&gfx)?;
        match press {
            Some(StripPress::Panel(_)) | None => Ok(None),
            Some(StripPress::SystemMenu {
                button,
                anchor,
                placement,
            }) => app.system_menu_from(button, anchor, placement),
            Some(StripPress::InputMenu { anchor, placement }) => Ok(Some(Outside::InputMenu {
                gfx,
                anchor,
                look: crate::appearance::menu_bar(),
                placement,
            })),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_takes_the_whole_dock_edge() {
        let screen = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            strip_place(DockEdge::Bottom, screen, 46),
            RECT {
                top: 1034,
                ..screen
            }
        );
        assert_eq!(
            strip_place(DockEdge::Left, screen, 46),
            RECT {
                right: 46,
                ..screen
            }
        );
        assert_eq!(
            strip_place(DockEdge::Right, screen, 46),
            RECT {
                left: 1874,
                ..screen
            }
        );
    }
}
