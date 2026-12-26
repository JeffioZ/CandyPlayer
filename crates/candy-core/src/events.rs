//! Unified Command & DomainEvent bus decoupling UI, Core, and Engine.

use crate::state::{
    AfterPlayAction, AspectRatio, AudioScene, ChannelMode, ErrorRecoveryState, FitMode,
    FormatCertification, LoopMode, PlaybackSnapshot, VideoMode,
};
use async_channel::{Receiver, Sender};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum PlayerCommand {
    OpenMedia { path: PathBuf, play_immediately: bool },
    EnqueueMedia { paths: Vec<PathBuf> },
    TogglePlayPause,
    SetPaused(bool),
    Stop,
    SeekAbsolute(f64),
    SeekRelative(f64),
    FrameStepForward,
    FrameStepBackward,
    NextItem,
    PrevItem,
    SetVolume { percent: u16, allow_boost_above_100: bool },
    ToggleMute,
    SetSpeed(f64),
    SetTempHoldSpeed(Option<f64>),
    SelectAudioTrack(i64),
    AddExternalAudio(PathBuf),
    SelectPrimarySubtitle(Option<i64>),
    SelectSecondarySubtitle(Option<i64>),
    AddExternalSubtitle(PathBuf),
    SetVideoMode(VideoMode),
    SetAspectRatio(AspectRatio),
    SetFitMode(FitMode),
    RotateQuarterTurns(i32),
    ToggleFlipHorizontal,
    ToggleFlipVertical,
    SetColorTuning {
        brightness: i8,
        contrast: i8,
        saturation: i8,
        hue: i8,
        gamma: i8,
    },
    ResetVideoTuning,
    SetAudioScene(AudioScene),
    SetChannelMode(ChannelMode),
    AdjustAudioDelayMs(i64),
    SetAudioOnlyMode(bool),
    AdjustSubtitleDelayMs(i64),
    SetAssOverride(bool),
    ToggleHardwareDecodeOverride,
    ToggleHdrPassthroughOverride,
    SetAbLoopPoint,
    ClearAbLoop,
    MarkIntroSkipNow,
    MarkOutroSkipNow,
    SetLoopMode(LoopMode),
    SetAfterPlayAction(AfterPlayAction),
    TakeScreenshot { include_subtitles: bool },
    SelectBlurayTitle(u32),
}

#[derive(Debug, Clone)]
pub enum DomainEvent {
    SnapshotUpdated(Box<PlaybackSnapshot>),
    FormatBadgeTriggered(FormatCertification),
    StatusHud {
        icon: &'static str,
        message: String,
        meter_ratio: Option<f32>,
        is_warning: bool,
    },
    ScreenshotSaved {
        path: PathBuf,
        resolution: String,
        copied_to_clipboard: bool,
    },
    PlaybackError(ErrorRecoveryState),
    HeadphoneDisconnectedAutoPaused,
    HardwareFallbackNotice {
        reason: String,
    },
}

#[derive(Clone)]
pub struct EventBus {
    cmd_tx: Sender<PlayerCommand>,
    cmd_rx: Receiver<PlayerCommand>,
    evt_tx: Sender<DomainEvent>,
    evt_rx: Receiver<DomainEvent>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = async_channel::bounded(256);
        let (evt_tx, evt_rx) = async_channel::bounded(256);
        Self {
            cmd_tx,
            cmd_rx,
            evt_tx,
            evt_rx,
        }
    }

    pub fn send_command(&self, cmd: PlayerCommand) -> bool {
        self.cmd_tx.try_send(cmd).is_ok()
    }

    pub fn publish_event(&self, evt: DomainEvent) -> bool {
        self.evt_tx.try_send(evt).is_ok()
    }

    pub fn command_receiver(&self) -> Receiver<PlayerCommand> {
        self.cmd_rx.clone()
    }

    pub fn event_receiver(&self) -> Receiver<DomainEvent> {
        self.evt_rx.clone()
    }
}
