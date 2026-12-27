//! Shared Mineral Cobalt vector arc Spinner (`13px / 22px / 26px`) & `>= 420ms` anti-flicker loading latch.

use crate::theme::tokens::ThemeTokens;
use gpui::{
    Animation, AnimationExt as _, AnyElement, IntoElement, ParentElement, Styled,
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

pub fn spinner_arc(size: SpinnerSize, tokens: ThemeTokens) -> AnyElement {
    let s = size.px();
    div()
        .w(px(s))
        .h(px(s))
        .child(
            svg()
                .data(SPINNER_ARC_SVG)
                .size(px(s))
                .text_color(tokens.accent_primary)
                .with_animation(
                    "candy-spinner-rotate",
                    Animation::new(Duration::from_millis(820)).repeat(),
                    |el, delta| el.with_transformation(Transformation::rotate(radians(delta * std::f32::consts::TAU))),
                ),
        )
        .into_any_element()
}

/// Guarantees loading/busy indicators stay visible for at least `420ms` once triggered (no 1-frame flash).
#[derive(Debug, Clone, Default)]
pub struct MinDisplayLatch {
    shown_at: Option<Instant>,
    raw_active: bool,
}

impl MinDisplayLatch {
    pub fn set_active(&mut self, active: bool) {
        if active && !self.raw_active {
            self.shown_at = Some(Instant::now());
        }
        self.raw_active = active;
    }

    pub fn is_visible(&mut self) -> bool {
        if self.raw_active {
            return true;
        }
        if let Some(t0) = self.shown_at {
            if t0.elapsed() < MIN_LOADING_DISPLAY {
                return true;
            }
            self.shown_at = None;
        }
        false
    }
}
