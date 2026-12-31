//! Independent `376px` Subtitle / Synced Lyrics popover (`[ 字幕 | 字幕调节 ]`).

use crate::app_shell::PlayerShell;
use crate::components::button::secondary_button;
use crate::components::motion::{
    animate_pane_reveal, compute_control_popover_left, present_anchored_bottom_popover,
};
use crate::components::pill_group::pill_tabs_full;
use crate::components::scrollbar::with_vertical_scrollbar;
use crate::controller::ActivePopover;
use crate::overlays::sub_tune_pane::{
    dashed_add_btn, render_audio_lyrics_popover, render_sub_style_tune_tab, sub_row,
};
use candy_core::state::{MediaKind, SubtitleTrackKind};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div,
    px,
};

pub fn render_sub_popover(
    shell: &PlayerShell,
    win_w: f32,
    win_h: f32,
    cx: &mut Context<PlayerShell>,
) -> Option<AnyElement> {
    let is_closing = shell.ctrl.is_popover_closing(ActivePopover::Subtitle);
    if shell.ctrl.active_popover != Some(ActivePopover::Subtitle) && !is_closing {
        return None;
    }
    let ctrl = &shell.ctrl;
    let tokens = ctrl.tokens();
    let is_audio = ctrl.snapshot.media_kind == MediaKind::Audio || ctrl.snapshot.audio_only_mode;
    let anim_id = SharedString::from(if is_closing {
        format!("sub-pop-exit-{}", ctrl.popover_seq)
    } else {
        format!("sub-pop-{}", ctrl.popover_seq)
    });

    if is_audio {
        return Some(render_audio_lyrics_popover(shell, win_w, anim_id, is_closing, cx));
    }

    let left_px = compute_control_popover_left(win_w, 376.0, 151.0);
    let max_body_h = (win_h - 230.0).clamp(210.0, 268.0);
    let tune_tab = ctrl.sub_popover_tune_tab;
    let active_kind = ctrl
        .snapshot
        .sub_tracks
        .iter()
        .find(|t| Some(t.id) == ctrl.snapshot.active_sub_id)
        .and_then(|t| t.sub_kind)
        .unwrap_or(SubtitleTrackKind::SrtOrVtt);

    let body = if !tune_tab {
        let off_selected = ctrl.snapshot.active_sub_id.is_none();
        let mut list = div()
            .id("sub-track-scroll")
            .max_h(px((max_body_h - 96.0).max(96.0)))
            .pr(px(8.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(crate::components::popover_row::selectable_track_row(
                "sub-trk-off-item",
                ctrl.i18n.tr("sub_off").to_string(),
                None,
                None,
                off_selected,
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.ctrl.snapshot.active_sub_id = None;
                    this.ctrl.snapshot.secondary_sub_id = None;
                    let _ = this.ctrl.engine.select_subtitles(None, None);
                    cx.notify();
                }),
            ));

        for (idx, trk) in ctrl.snapshot.sub_tracks.iter().enumerate() {
            let tid = trk.id;
            let selected = ctrl.snapshot.active_sub_id == Some(tid);
            let is_ext = trk.is_external;
            let badge = if is_ext {
                ctrl.i18n.tr("badge_external").to_string()
            } else {
                trk.meta_summary.clone()
            };
            list = list.child(crate::components::popover_row::selectable_track_row(
                format!("sub-trk-{idx}"),
                trk.title.clone(),
                None,
                Some((badge, is_ext)),
                selected,
                tokens,
                cx.listener(move |this, _, _, cx| {
                    this.ctrl.snapshot.active_sub_id = Some(tid);
                    let sec = this.ctrl.snapshot.secondary_sub_id.filter(|&s| s != tid);
                    let _ = this.ctrl.engine.select_subtitles(Some(tid), sec);
                    cx.notify();
                }),
            ));
        }

        let sec_label = ctrl
            .snapshot
            .secondary_sub_id
            .and_then(|sid| ctrl.snapshot.sub_tracks.iter().find(|t| t.id == sid))
            .map(|t| t.short_tag.clone())
            .unwrap_or_else(|| ctrl.i18n.tr("opt_none").into());

        let scroll_list =
            with_vertical_scrollbar("sub-trk-scrollbar", list, &ctrl.scrolls.sub_tracks, ctrl, cx);

        let pane = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(8.0))
            .child(scroll_list)
            .child(sub_row(
                ctrl.i18n.tr("sub_secondary"),
                ctrl.snapshot.sub_tracks.len() < 2,
                secondary_button(
                    "sub-sec-cycle",
                    sec_label,
                    tokens,
                    ctrl.snapshot.secondary_sub_id.is_some(),
                    ctrl.snapshot.sub_tracks.len() < 2,
                    cx.listener(|this, _, _, cx| {
                        let candidates: Vec<i64> = this
                            .ctrl
                            .snapshot
                            .sub_tracks
                            .iter()
                            .map(|t| t.id)
                            .filter(|&id| Some(id) != this.ctrl.snapshot.active_sub_id)
                            .collect();
                        let next_sec = match this.ctrl.snapshot.secondary_sub_id {
                            None => candidates.first().copied(),
                            Some(cur) => candidates
                                .iter()
                                .position(|&x| x == cur)
                                .and_then(|i| candidates.get(i + 1).copied()),
                        };
                        this.ctrl.snapshot.secondary_sub_id = next_sec;
                        let _ = this
                            .ctrl
                            .engine
                            .select_subtitles(this.ctrl.snapshot.active_sub_id, next_sec);
                        cx.notify();
                    }),
                ),
                tokens,
            ))
            .child(dashed_add_btn(
                "sub-add-ext-btn",
                ctrl.i18n.tr("sub_add_ext"),
                tokens,
                cx.listener(|this, _, _, cx| {
                    this.load_external_subtitle_async(cx);
                }),
            ));
        if ctrl.popover_tab_switch_seq > 0 {
            animate_pane_reveal(
                SharedString::from(format!("sub-pane-tracks-{}", ctrl.popover_tab_switch_seq)),
                pane,
            )
        } else {
            pane.into_any_element()
        }
    } else {
        render_sub_style_tune_tab(shell, max_body_h, active_kind, cx)
    };

    Some(present_anchored_bottom_popover(
        anim_id,
        left_px,
        88.0,
        ctrl.popover_sibling_switch,
        is_closing,
        crate::components::popover_row::popover_card("sub-popover", 376.0, tokens)
            .child(pill_tabs_full(
                "sub-pop-tabs",
                &[
                    (false, ctrl.i18n.tr("sub_tracks")),
                    (true, ctrl.i18n.tr("sub_tune")),
                ],
                tune_tab,
                tokens,
                cx.listener(|this, &tab, _, cx| {
                    if this.ctrl.sub_popover_tune_tab != tab {
                        this.ctrl.sub_popover_tune_tab = tab;
                        this.ctrl.popover_tab_switch_seq =
                            this.ctrl.popover_tab_switch_seq.wrapping_add(1);
                    }
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .w_full()
                    .h(px(max_body_h))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(body),
            ),
    ))
}
