//! Shared Mineral Cobalt vector arc Spinner (`13px / 22px / 26px`) & `>= 420ms` anti-flicker loading latch.

use crate::components::motion::is_reduced_motion;
use crate::theme::tokens::ThemeTokens;
use gpui::{
    Animation, AnimationExt as _, AnyElement, ElementId, IntoElement, ParentElement, Styled,
    Transformation, div, px, radians, svg,
};
use std::time::{Duration, Instant};

pub const MIN_LOADING_DISPLAY: Duration = Duration::from_millis(420);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinnerSize {
    Small13,
    Medium22,
    Large26,
}

impl SpinnerSize {
    pub fn px(self) -> f32 {
        match self {
            Self::Small13 => 13.0,
            Self::Medium22 => 22.0,
            Self::Large26 => 26.0,
        }
    }
}

const SPINNER_ARC_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28" fill="none"><circle cx="14" cy="14" r="10.5" stroke="currentColor" stroke-opacity="0.20" stroke-width="2.5"/><path d="M14 3.5A10.5 10.5 0 0 1 24.5 14" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"/></svg>"#;

pub fn spinner_arc(
    id: impl Into<ElementId>,
    size: SpinnerSize,
    tokens: ThemeTokens,
) -> AnyElement {
    spinner_arc_colored(id, size, tokens.accent_primary)
}

pub fn spinner_arc_colored(
    id: impl Into<ElementId>,
    size: SpinnerSize,
    color: gpui::Rgba,
) -> AnyElement {
    let s = size.px();
    let icon = svg()
        .data(SPINNER_ARC_SVG)
        .size(px(s))
        .text_color(color);
    let animated = if is_reduced_motion() {
        icon.with_animation(
            id,
            Animation::new(Duration::from_millis(1800)).repeat(),
            |el, delta| {
                let wave = 0.5 - 0.5 * (delta * std::f32::consts::TAU).cos();
                el.opacity(0.42 + 0.58 * wave)
            },
        )
        .into_any_element()
    } else {
        icon.with_animation(
            id,
            Animation::new(Duration::from_millis(820)).repeat(),
            |el, delta| {
                el.with_transformation(Transformation::rotate(radians(
                    delta * std::f32::consts::TAU,
                )))
            },
        )
        .into_any_element()
    };
    div()
        .w(px(s))
        .h(px(s))
        .child(animated)
        .into_any_element()
}

/// Guarantees loading/busy indicators stay visible for at least `min_display` once shown (no 1-frame flash),
/// with an optional `defer` grace window so fast local loads finish cleanly without ever showing a spinner.
#[derive(Debug, Clone)]
pub struct MinDisplayLatch {
    activated_at: Option<Instant>,
    shown_at: Option<Instant>,
    raw_active: bool,
    defer: Duration,
    min_display: Duration,
}

impl Default for MinDisplayLatch {
    fn default() -> Self {
        Self {
            activated_at: None,
            shown_at: None,
            raw_active: false,
            defer: Duration::ZERO,
            min_display: MIN_LOADING_DISPLAY,
        }
    }
}

impl MinDisplayLatch {
    pub fn with_defer(defer: Duration) -> Self {
        Self {
            activated_at: None,
            shown_at: None,
            raw_active: false,
            defer,
            min_display: Duration::from_millis(350),
        }
    }

    pub fn set_active(&mut self, active: bool) {
        if active && !self.raw_active {
            let now = Instant::now();
            self.activated_at = Some(now);
            if self.defer.is_zero() {
                self.shown_at = Some(now);
            }
        } else if !active {
            self.activated_at = None;
        }
        self.raw_active = active;
    }

    /// Immediately clear all active/latched state (e.g., on explicit Stop Playback).
    pub fn reset(&mut self) {
        self.activated_at = None;
        self.shown_at = None;
        self.raw_active = false;
    }

    pub fn is_visible(&mut self) -> bool {
        if self.raw_active {
            if self.shown_at.is_some() {
                return true;
            }
            if self.activated_at.is_some_and(|t| t.elapsed() >= self.defer) {
                self.shown_at = Some(Instant::now());
                return true;
            }
            return false;
        }
        if let Some(t0) = self.shown_at {
            if t0.elapsed() < self.min_display {
                return true;
            }
            self.shown_at = None;
        }
        false
    }
}
