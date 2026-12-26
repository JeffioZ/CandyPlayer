//! Audio/video playback engine abstraction (`libmpv vo=gpu-next` runtime FFI + headless mock + smart AV policy).

pub mod backend;
pub mod bluray;
pub mod deferred;
pub mod gyro;
pub mod mediainfo;
pub mod mpv;
pub mod smart_policy;
pub mod thumbnail;
