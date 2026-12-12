//! Muelle-sj: the menu bar on the dock's line ("Menu bar with the dock").
//!
//! Each dock (the primary one and those on the other displays) gets a strip
//! of the menu bar along its edge; see `menubar::strip`. The dock says where
//! (from its resting place) and when it shows (with the dock itself).

use muelle_core::{frame::DockEdge, layout::Rect};
use windows::Win32::Foundation::{HWND, RECT};

use crate::menubar::{StripPress, StripSpec};

use super::{App, Outside, Stage, with_app_then};

/// Room around the dock across the strip when the dock touches the edge,
/// in logical pixels.
const MIN_MARGIN: f32 = 4.0;

/// Where the strip for the dock of `stage` goes.
fn spec_for(stage: &Stage, visible: bool, below: Option<(isize, isize)>) -> StripSpec {
    let body = stage.screen_rect(Rect {
        x: 0.0,
        y: 0.0,
        width: stage.layout.width,
        height: stage.layout.height,
    });
    let screen = stage.key.screen;
    let least = (MIN_MARGIN * stage.scale).round() as i32;
    let (rect, dock) = strip_place(stage.key.edge, screen, body, least);
    StripSpec {
        screen,
        rect,
        edge: stage.key.edge,
        dock,
        scale: stage.scale,
        visible,
        below,
        dimmed: false,
    }
}

/// The strip on `screen` for a dock whose body is `body` on `edge`: as far
/// out from the dock as the dock is from the edge (at least `least`), and
/// where the dock is along it.
fn strip_place(edge: DockEdge, screen: RECT, body: RECT, least: i32) -> (RECT, (i32, i32)) {
    match edge {
        DockEdge::Bottom => {
            let margin = (screen.bottom - body.bottom).max(least);
            (
                RECT {
                    top: body.top - margin,
                    ..screen
                },
                (body.left, body.right),
            )
        }
        DockEdge::Left => {
            let margin = (body.left - screen.left).max(least);
            (
                RECT {
                    right: body.right + margin,
                    ..screen
                },
                (body.top, body.bottom),
            )
        }
        DockEdge::Right => {
            let margin = (screen.right - body.right).max(least);
            (
                RECT {
                    left: body.left - margin,
                    ..screen
                },
                (body.top, body.bottom),
            )
        }
    }
}

impl App {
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
        bar.dismiss_panels(&gfx)?;
        match bar.strip_press(hwnd, x, y, context) {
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
            None => Ok(None),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strip_runs_along_the_dock_edge_with_the_dock_inside() {
        let screen = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        // 8 px off the bottom edge: 8 px above it too.
        let bottom = RECT {
            left: 700,
            top: 1002,
            right: 1220,
            bottom: 1072,
        };
        assert_eq!(
            strip_place(DockEdge::Bottom, screen, bottom, 4),
            (RECT { top: 994, ..screen }, (700, 1220))
        );
        // Touching the edge: the least room, on the far side.
        let left = RECT {
            left: 0,
            top: 300,
            right: 70,
            bottom: 780,
        };
        assert_eq!(
            strip_place(DockEdge::Left, screen, left, 4),
            (
                RECT {
                    right: 74,
                    ..screen
                },
                (300, 780)
            )
        );
        let right = RECT {
            left: 1840,
            top: 300,
            right: 1910,
            bottom: 780,
        };
        assert_eq!(
            strip_place(DockEdge::Right, screen, right, 4).0,
            RECT {
                left: 1830,
                ..screen
            }
        );
    }
}
