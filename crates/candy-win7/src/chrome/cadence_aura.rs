//! 1:1 port of CandyPlayer's V3-B `CadenceAuraState` logo animation engine (`candy-ui/src/chrome/cadence_aura.rs`):
//! - 100% complete static V3-B Brand Mark on Frame 1 (`0ms` block)
//! - `180ms` settle delay -> `840ms` Cadence Aura intro (radial outer glow, 2 staggered squircle waves, 1:30 spark, `1.05x` Z-lift, `-12°` C-frame recoil, `1.09x` core breath, beat-dot glint & diagonal glaze sheen) -> `0fps` static rest!
//! - Interactive `0.93x` press compress (`80ms`) & Tap-to-Tick (`90ms` debounce, up to 5 stacked waves + spark).

use crate::components::icons::rasterize_svg_color_image;
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::f32::consts::{FRAC_PI_4, PI, SQRT_2};
use std::fmt::Write as _;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const CANVAS_CSS_PX: f32 = 168.0;
const CANVAS_RASTER_PX: u32 = 336;
const INTRO_DUR_SEC: f32 = 0.84;
const TAP_DUR_SEC: f32 = 0.50;

static STATIC_REST_IMAGE: LazyLock<ColorImage> = LazyLock::new(|| {
    let svg = build_cadence_svg(&CadenceSample::rest());
    rasterize_svg_color_image(svg.as_bytes(), CANVAS_RASTER_PX, CANVAS_RASTER_PX)
});

#[derive(Debug, Clone, Copy)]
struct RippleSlot {
    start: Instant,
    strong: bool,
    with_spark: bool,
}

#[derive(Debug, Clone, Copy)]
struct SampledWave {
    ease: f32,
    fade: f32,
    strong: bool,
    with_spark: bool,
    progress: f32,
}

#[derive(Debug, Clone)]
struct CadenceSample {
    body_scale: f32,
    aura_energy: f32,
    inner_charge: f32,
    ring_rot_deg: f32,
    core_scale: f32,
    dot_radial_kick: f32,
    dot_scale: f32,
    dot_glint: f32,
    sheen_progress: Option<f32>,
    waves: Vec<SampledWave>,
}

impl CadenceSample {
    fn rest() -> Self {
        Self {
            body_scale: 1.0,
            aura_energy: 0.0,
            inner_charge: 0.0,
            ring_rot_deg: 0.0,
            core_scale: 1.0,
            dot_radial_kick: 0.0,
            dot_scale: 1.0,
            dot_glint: 0.0,
            sheen_progress: None,
            waves: Vec::new(),
        }
    }

    fn is_pure_rest(&self) -> bool {
        (self.body_scale - 1.0).abs() < 0.001
            && self.aura_energy < 0.003
            && self.inner_charge < 0.003
            && self.ring_rot_deg.abs() < 0.05
            && (self.core_scale - 1.0).abs() < 0.001
            && self.dot_radial_kick < 0.005
            && self.sheen_progress.is_none()
            && self.waves.is_empty()
    }
}

pub struct CadenceAuraState {
    entered_at: Instant,
    intro_played: bool,
    intro_started_at: Option<Instant>,
    last_tap_at: Option<Instant>,
    ripples: [Option<RippleSlot>; 5],
    ripple_cursor: usize,
    pressed: bool,
    press_scale: f32,
    press_anim: Option<(Instant, f32, f32)>,
    texture: Option<TextureHandle>,
    showing_rest: bool,
}

impl Default for CadenceAuraState {
    fn default() -> Self {
        Self {
            entered_at: Instant::now(),
            intro_played: false,
            intro_started_at: None,
            last_tap_at: None,
            ripples: [None; 5],
            ripple_cursor: 0,
            pressed: false,
            press_scale: 1.0,
            press_anim: None,
            texture: None,
            showing_rest: false,
        }
    }
}

impl CadenceAuraState {
    pub fn invalidate_texture(&mut self) {
        self.texture = None;
        self.showing_rest = false;
    }

    pub fn set_pressed(&mut self, next_pressed: bool) {
        if self.pressed == next_pressed {
            return;
        }
        let now = Instant::now();
        self.press_scale = self.eval_press_scale(now);
        self.pressed = next_pressed;
        let target = if next_pressed { 0.93 } else { 1.0 };
        self.press_anim = Some((now, self.press_scale, target));
    }

    pub fn trigger_tap(&mut self) {
        let now = Instant::now();
        if self
            .last_tap_at
            .is_some_and(|prev| now.duration_since(prev) < Duration::from_millis(90))
        {
            return;
        }
        self.last_tap_at = Some(now);
        self.spawn_ripple(now, true, true);
    }

    fn spawn_ripple(&mut self, start: Instant, strong: bool, with_spark: bool) {
        self.ripples[self.ripple_cursor] = Some(RippleSlot {
            start,
            strong,
            with_spark,
        });
        self.ripple_cursor = (self.ripple_cursor + 1) % self.ripples.len();
    }

    fn eval_press_scale(&mut self, now: Instant) -> f32 {
        let Some((t0, from, to)) = self.press_anim else {
            return self.press_scale;
        };
        let t = (now.duration_since(t0).as_secs_f32() / 0.08).clamp(0.0, 1.0);
        let eased = ease_out_cubic(t);
        self.press_scale = from + (to - from) * eased;
        if t >= 1.0 {
            self.press_anim = None;
        }
        self.press_scale
    }

    /// Update the reusable GPU texture only while active, returning the texture ID and scheduling
    /// the next repaint ONLY while animation is live (`0fps` standby at rest!).
    pub fn update_and_texture(&mut self, ctx: &egui::Context) -> egui::TextureId {
        let now = Instant::now();
        if !self.intro_played {
            let elapsed = now.duration_since(self.entered_at);
            if elapsed >= Duration::from_millis(180) {
                self.intro_played = true;
                self.intro_started_at = Some(now);
                self.spawn_ripple(now + Duration::from_millis(16), true, true);
                self.spawn_ripple(now + Duration::from_millis(160), false, false);
            } else if let Some(wait) = Duration::from_millis(180).checked_sub(elapsed) {
                ctx.request_repaint_after(wait + Duration::from_millis(4));
            }
        }

        let mut active = false;
        let p_scale = self.eval_press_scale(now);
        if self.press_anim.is_some() {
            active = true;
        }

        let mut lift_scale = 1.0f32;
        let mut s = CadenceSample::rest();

        if let Some(t0) = self.intro_started_at {
            let p = now.duration_since(t0).as_secs_f32() / INTRO_DUR_SEC;
            if p < 1.0 {
                active = true;
                lift_scale = 1.0 + 0.05 * (ease_out_cubic(seg(p, 0.0, 0.56)) * PI).sin();
                s.aura_energy = (ease_out_cubic(seg(p, 0.0, 0.86)) * PI).sin().max(0.0);
                s.inner_charge = (ease_out_cubic(seg(p, 0.02, 0.64)) * PI).sin().max(0.0);
                let rot_wave = (ease_out_cubic(seg(p, 0.0, 0.70)) * PI).sin();
                s.ring_rot_deg = -12.0 * rot_wave * (1.0 - seg(p, 0.35, 0.72));
                s.core_scale = 1.0 + 0.09 * (seg(p, 0.08, 0.58) * PI).sin();
                let kt = seg(p, 0.32, 0.72);
                let kw = if kt > 0.0 && kt < 1.0 {
                    (kt * PI).sin()
                } else {
                    0.0
                };
                s.dot_radial_kick = 1.9 * kw;
                s.dot_scale = 1.0 + 0.16 * kw;
                s.dot_glint = kw;
                let st = seg(p, 0.42, 0.90);
                if st > 0.0 && st < 1.0 {
                    s.sheen_progress = Some(ease_in_out_cubic(st));
                }
            } else {
                self.intro_started_at = None;
            }
        }

        if let Some(tp0) = self.last_tap_at {
            let tp = now.duration_since(tp0).as_secs_f32() / TAP_DUR_SEC;
            if tp < 1.0 {
                active = true;
                let tap_lift = (ease_out_cubic(seg(tp, 0.0, 0.55)) * PI).sin();
                lift_scale = lift_scale.max(1.0 + 0.04 * tap_lift);
                s.aura_energy = s.aura_energy.max((ease_out_cubic(tp) * PI).sin() * 0.85);
                s.inner_charge = s
                    .inner_charge
                    .max((ease_out_cubic(seg(tp, 0.0, 0.68)) * PI).sin() * 0.85);
                let rt = seg(tp, 0.0, 0.58);
                s.ring_rot_deg += -6.0 * (rt * PI).sin() * (1.0 - rt);
                let kt = seg(tp, 0.02, 0.50);
                let kw = if kt > 0.0 && kt < 1.0 {
                    (kt * PI).sin()
                } else {
                    0.0
                };
                s.dot_radial_kick = s.dot_radial_kick.max(2.0 * kw);
                s.dot_scale = s.dot_scale.max(1.0 + 0.20 * kw);
                s.dot_glint = s.dot_glint.max(kw);
                let st = seg(tp, 0.10, 0.76);
                if st > 0.0 && st < 1.0 {
                    s.sheen_progress = Some(ease_in_out_cubic(st));
                }
            } else {
                self.last_tap_at = None;
            }
        }

        s.body_scale = lift_scale * p_scale;

        for slot in &mut self.ripples {
            if let Some(r) = *slot {
                if now < r.start {
                    active = true;
                    continue;
                }
                let dur = if r.strong { 0.76 } else { 0.66 };
                let rt = now.duration_since(r.start).as_secs_f32() / dur;
                if rt < 1.0 {
                    active = true;
                    s.waves.push(SampledWave {
                        ease: 1.0 - (1.0 - rt).powi(4),
                        fade: (1.0 - rt).powf(1.5),
                        strong: r.strong,
                        with_spark: r.with_spark,
                        progress: rt,
                    });
                } else {
                    *slot = None;
                }
            }
        }

        if active {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        let tex = self.texture.get_or_insert_with(|| {
            self.showing_rest = true;
            ctx.load_texture(
                "candy_cadence_aura_v3b",
                STATIC_REST_IMAGE.clone(),
                TextureOptions::LINEAR,
            )
        });

        if s.is_pure_rest() {
            if !self.showing_rest {
                tex.set(STATIC_REST_IMAGE.clone(), TextureOptions::LINEAR);
                self.showing_rest = true;
            }
        } else {
            let svg = build_cadence_svg(&s);
            let frame = rasterize_svg_color_image(svg.as_bytes(), CANVAS_RASTER_PX, CANVAS_RASTER_PX);
            tex.set(frame, TextureOptions::LINEAR);
            self.showing_rest = false;
        }

        tex.id()
    }
}

fn seg(t: f32, start: f32, end: f32) -> f32 {
    ((t - start) / (end - start)).clamp(0.0, 1.0)
}

fn ease_out_cubic(x: f32) -> f32 {
    1.0 - (1.0 - x).powi(3)
}

fn ease_in_out_cubic(x: f32) -> f32 {
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) * 0.5
    }
}

fn build_cadence_svg(s: &CadenceSample) -> String {
    let cx = CANVAS_CSS_PX * 0.5;
    let cy = CANVAS_CSS_PX * 0.5;
    let dp_scale = 80.0 / 64.0;
    let tile_scale = (80.0 / 102.0) * s.body_scale;
    let sky_alpha = 0.15 + s.inner_charge * 0.24;
    let cyan_alpha = 0.10 + s.inner_charge * 0.20;

    let rot_rad = s.ring_rot_deg.to_radians();
    let dot_orbit = 20.5 * SQRT_2 + s.dot_radial_kick * 1.3;
    let dot_angle = -FRAC_PI_4 + rot_rad;
    let dot_x = 54.0 + dot_orbit * dot_angle.cos();
    let dot_y = 54.0 + dot_orbit * dot_angle.sin();
    let dot_r = 5.4 * s.dot_scale;
    let dot_gx = dot_x - 1.5 * s.dot_scale;
    let dot_gy = dot_y - 1.7 * s.dot_scale;
    let dot_gr = 6.8 * s.dot_scale;

    let mut out = String::with_capacity(3400);
    let _ = write!(
        out,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="168" height="168" viewBox="0 0 168 168" fill="none"><defs><linearGradient id="bg" x1="22" y1="14" x2="88" y2="96" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#222836"/><stop offset="55%" stop-color="#151922"/><stop offset="100%" stop-color="#0D1017"/></linearGradient><radialGradient id="sky" cx="34" cy="24" r="54" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#60A5FA" stop-opacity="{sky_alpha:.4}"/><stop offset="100%" stop-color="#60A5FA" stop-opacity="0"/></radialGradient><radialGradient id="cyan" cx="84" cy="86" r="40" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#38BDF8" stop-opacity="{cyan_alpha:.4}"/><stop offset="100%" stop-color="#38BDF8" stop-opacity="0"/></radialGradient><linearGradient id="fg" x1="54" y1="28" x2="54" y2="80" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#FFFFFF"/><stop offset="68%" stop-color="#F2F7FF"/><stop offset="100%" stop-color="#DCEBFF"/></linearGradient><radialGradient id="core" cx="51.2" cy="50.8" r="17.5" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#FFFFFF"/><stop offset="52%" stop-color="#E4F3FF"/><stop offset="100%" stop-color="#9BC9FF"/></radialGradient><radialGradient id="dot" cx="{dot_gx:.2}" cy="{dot_gy:.2}" r="{dot_gr:.2}" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#F7FCFF"/><stop offset="48%" stop-color="#C9E9FF"/><stop offset="100%" stop-color="#85C5FA"/></radialGradient><clipPath id="tile"><rect x="3" y="3" width="102" height="102" rx="26"/></clipPath>"##
    );

    if s.aura_energy > 0.005 {
        let a0 = s.aura_energy * 0.30;
        let a1 = a0 * 0.42;
        let gr = (44.0 + s.aura_energy * 12.0) * dp_scale;
        let _ = write!(
            out,
            r##"<radialGradient id="aura" cx="{cx:.1}" cy="{cy:.1}" r="{gr:.2}" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#60A5FA" stop-opacity="{a0:.4}"/><stop offset="55%" stop-color="#38BDF8" stop-opacity="{a1:.4}"/><stop offset="100%" stop-color="#38BDF8" stop-opacity="0"/></radialGradient>"##
        );
    }

    if let Some(sp) = s.sheen_progress {
        let sweep_x = -56.0 + sp * 224.0;
        let x1 = sweep_x - 29.0;
        let x2 = sweep_x + 29.0;
        let _ = write!(
            out,
            r##"<linearGradient id="sheen" x1="{x1:.2}" y1="3" x2="{x2:.2}" y2="105" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#FFFFFF" stop-opacity="0"/><stop offset="50%" stop-color="#FFFFFF" stop-opacity="0.21"/><stop offset="100%" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient>"##
        );
    }
    out.push_str("</defs>");

    if s.aura_energy > 0.005 {
        let gr = (44.0 + s.aura_energy * 12.0) * dp_scale;
        let _ = write!(
            out,
            r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{gr:.2}" fill="url(#aura)"/>"#
        );
    }

    for w in &s.waves {
        let half = 40.0 + w.ease * if w.strong { 22.0 } else { 18.0 } * dp_scale;
        let rr = (20.4 + w.ease * if w.strong { 18.0 } else { 15.0 } * dp_scale).min(half);
        let alpha = w.fade * if w.strong { 0.48 } else { 0.28 };
        let sw = (if w.strong { 1.35 } else { 1.0 }) * (1.0 - w.ease * 0.45) * dp_scale;
        let rx_x = cx - half;
        let rx_y = cy - half;
        let side = half * 2.0;
        let _ = write!(
            out,
            r##"<rect x="{rx_x:.2}" y="{rx_y:.2}" width="{side:.2}" height="{side:.2}" rx="{rr:.2}" stroke="#7DD3FC" stroke-opacity="{alpha:.4}" stroke-width="{sw:.2}"/>"##
        );
        if w.with_spark && w.progress < 0.85 {
            let exact_dist = SQRT_2 * (half - rr) + rr;
            let sx = cx + exact_dist * 0.707_106_77;
            let sy = cy - exact_dist * 0.707_106_77;
            let sr = ((2.1 - w.ease * 1.0) * dp_scale).max(0.6);
            let sa = w.fade * 0.9;
            let _ = write!(
                out,
                r##"<circle cx="{sx:.2}" cy="{sy:.2}" r="{sr:.2}" fill="#BAE6FD" fill-opacity="{sa:.4}"/>"##
            );
        }
    }

    let _ = write!(
        out,
        r##"<g transform="translate({cx:.1},{cy:.1}) scale({tile_scale:.4}) translate(-54,-54)">"##
    );
    out.push_str(
        r##"<rect x="3" y="6.5" width="102" height="102" rx="26" fill="#000000" fill-opacity="0.34"/>"##,
    );
    out.push_str(r#"<g clip-path="url(#tile)">"#);
    out.push_str(r#"<rect x="3" y="3" width="102" height="102" fill="url(#bg)"/>"#);
    out.push_str(r#"<rect x="3" y="3" width="102" height="102" fill="url(#sky)"/>"#);
    out.push_str(r#"<rect x="3" y="3" width="102" height="102" fill="url(#cyan)"/>"#);

    let c_path = "M 79 49 L 79 67 A 12 12 0 0 1 67 79 L 41 79 A 12 12 0 0 1 29 67 L 29 41 A 12 12 0 0 1 41 29 L 59 29";
    let p_path = "M 45.0 44.8 C 45.0 42.6 47.4 41.3 49.3 42.4 L 63.2 51.7 C 65.0 52.8 65.0 55.2 63.2 56.3 L 49.3 65.6 C 47.4 66.7 45.0 65.4 45.0 63.2 Z";
    let rot = s.ring_rot_deg;
    let cs = s.core_scale;

    for (dy, sw, dr, al) in [
        (2.8f32, 10.0f32, 6.1f32, 0.14f32),
        (1.9, 9.0, 5.7, 0.18),
        (1.2, 8.2, 5.4, 0.12),
    ] {
        let sdr = dr * s.dot_scale;
        let _ = write!(
            out,
            r##"<g transform="translate(0,{dy:.1})" opacity="{al:.2}"><path d="{c_path}" transform="rotate({rot:.2} 54 54)" stroke="#02050D" stroke-width="{sw:.1}" stroke-linecap="round" stroke-linejoin="round"/><path d="{p_path}" transform="translate(54,54) scale({cs:.4}) translate(-54,-54)" fill="#02050D"/><circle cx="{dot_x:.2}" cy="{dot_y:.2}" r="{sdr:.2}" fill="#02050D"/></g>"##
        );
    }

    let _ = write!(
        out,
        r##"<g transform="rotate({rot:.2} 54 54)"><path d="{c_path}" stroke="url(#fg)" stroke-width="8.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M 29 52 L 29 41 A 12 12 0 0 1 41 29 L 56 29" stroke="#FFFFFF" stroke-opacity="0.55" stroke-width="1.35" stroke-linecap="round"/></g>"##
    );

    let _ = write!(
        out,
        r##"<g transform="translate(54,54) scale({cs:.4}) translate(-54,-54)"><path d="{p_path}" fill="url(#core)"/><ellipse cx="49.2" cy="47.8" rx="2.3" ry="1.35" transform="rotate(-30 49.2 47.8)" fill="#FFFFFF" fill-opacity="0.76"/></g>"##
    );

    let glint_a = 0.46 + s.dot_glint * 0.50;
    let glint_x = dot_x - 1.4 * s.dot_scale;
    let glint_y = dot_y - 1.4 * s.dot_scale;
    let glint_r = (1.15 + s.dot_glint * 0.45) * s.dot_scale;
    let _ = write!(
        out,
        r##"<circle cx="{dot_x:.2}" cy="{dot_y:.2}" r="{dot_r:.2}" fill="url(#dot)"/><circle cx="{glint_x:.2}" cy="{glint_y:.2}" r="{glint_r:.2}" fill="#FFFFFF" fill-opacity="{glint_a:.3}"/>"##
    );

    if s.sheen_progress.is_some() {
        out.push_str(r#"<rect x="3" y="3" width="102" height="102" fill="url(#sheen)"/>"#);
    }
    out.push_str("</g>");
    out.push_str(
        r##"<rect x="3.5" y="3.5" width="101" height="101" rx="25.5" stroke="#FFFFFF" stroke-opacity="0.11" stroke-width="1.1"/></g></svg>"##,
    );
    out
}
