//! Hardware multimedia key (`VK_MEDIA_*`) & Bluetooth transport polling helper.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    VK_MEDIA_STOP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemMediaKey {
    PlayPause,
    NextTrack,
    PrevTrack,
    Stop,
}

pub fn poll_pressed_media_key() -> Option<SystemMediaKey> {
    unsafe {
        if (GetAsyncKeyState(i32::from(VK_MEDIA_PLAY_PAUSE.0)) as u16 & 1) != 0 {
            Some(SystemMediaKey::PlayPause)
        } else if (GetAsyncKeyState(i32::from(VK_MEDIA_NEXT_TRACK.0)) as u16 & 1) != 0 {
            Some(SystemMediaKey::NextTrack)
        } else if (GetAsyncKeyState(i32::from(VK_MEDIA_PREV_TRACK.0)) as u16 & 1) != 0 {
            Some(SystemMediaKey::PrevTrack)
        } else if (GetAsyncKeyState(i32::from(VK_MEDIA_STOP.0)) as u16 & 1) != 0 {
            Some(SystemMediaKey::Stop)
        } else {
            None
        }
    }
}
