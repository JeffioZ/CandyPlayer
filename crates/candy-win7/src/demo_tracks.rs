//! Built-in interactive Demo Showcase tracks for immediate visual & lyrics verification on Windows 7
//! (even before dragging local video/audio files or placing a Win7-compatible `libmpv-2.dll`).

use crate::backdrop::AudioBackdropPalette;
use candy_core::subtitle::lyrics::{LyricDocument, parse_lyrics_str};
use egui::ColorImage;

#[derive(Debug, Clone)]
pub struct DemoTrack {
    pub title: &'static str,
    pub artist: &'static str,
    pub album: &'static str,
    pub spec_badge: &'static str,
    pub duration_sec: f64,
    pub palette: AudioBackdropPalette,
    pub cover_accent: (u8, u8, u8),
    pub cover_secondary: (u8, u8, u8),
    pub lyrics_lrc: &'static str,
}

pub const DEMO_TRACKS: &[DemoTrack] = &[
    DemoTrack {
        title: "琥珀夜航 (Amber Nocturne)",
        artist: "CandyPlayer Win7 Studio",
        album: "Obsidian Glass Technical Demo",
        spec_badge: "FLAC 24-bit / 96kHz",
        duration_sec: 196.0,
        palette: AudioBackdropPalette {
            base_top: (44, 29, 18),
            base_bottom: (16, 13, 10),
            primary_glow: (176, 114, 48),
            secondary_glow: (118, 66, 36),
            accent_bloom: (146, 92, 44),
        },
        cover_accent: (218, 148, 68),
        cover_secondary: (74, 42, 26),
        lyrics_lrc: "\
[00:00.00]CandyPlayer Windows 7 技术演示版
[00:00.00]Single-Window OpenGL + OldWin (YY-Thunks & VC-LTL5)
[00:04.50]零 DirectComposition 依赖 · 原生单窗口真透明毛玻璃合成
[00:04.50]Zero Win8+ DirectComposition · True Alpha Glass HUD
[00:10.00]线性光空间 4-Cloud 高斯环境光 · 告别 8-bit 暗部色带
[00:10.00]Linear-light Gaussian ambient mesh with TPDF IGN dithering
[00:16.00]切歌 720ms 正弦缓入缓出过渡 · 丝滑如油画融化
[00:16.00]720ms Sine Ease-In-Out backdrop crossfade on every track switch
[00:22.00]点击任意歌词行即可精准跳转播放进度
[00:22.00]Click any lyric line to seek immediately
[00:29.00]拖入本地 MP4 / MKV / FLAC / MP3 立即体验真实播放
[00:29.00]Drop local video or audio files anywhere onto the window
[00:37.00]按下 Ctrl+M 一键切换迷你音乐模式
[00:37.00]Press Ctrl+M to toggle compact Mini Music Mode
[00:45.00]共享 candy-core 与 candy-engine 核心架构 · 零代码分裂
[00:45.00]Powered by shared candy-core & candy-engine Rust crates
",
    },
    DemoTrack {
        title: "深蓝胶片 (Mineral Cobalt Cinema)",
        artist: "CandyPlayer Acoustics",
        album: "Win7 SP1 OpenGL 2.1+ Edition",
        spec_badge: "ALAC 24-bit / 192kHz",
        duration_sec: 224.0,
        palette: AudioBackdropPalette {
            base_top: (22, 35, 58),
            base_bottom: (11, 16, 28),
            primary_glow: (82, 132, 212),
            secondary_glow: (58, 92, 168),
            accent_bloom: (72, 114, 192),
        },
        cover_accent: (111, 160, 255),
        cover_secondary: (26, 46, 84),
        lyrics_lrc: "\
[00:00.00]切换至深蓝胶片主题 · 观察背景环境光 720ms 丝滑过渡
[00:00.00]Switched to Mineral Cobalt · Watch the 720ms smooth crossfade
[00:06.00]自动加载 Windows 7 系统微软雅黑 (msyh.ttf) 渲染中文
[00:06.00]Auto-loads native Win7 Microsoft YaHei for crisp CJK text
[00:13.00]内置 VC-LTL5 + YY-Thunks 垫片 · 免安装 VC++ 运行库
[00:13.00]Links system msvcrt.dll via VC-LTL5 & Win7 API thunks
[00:20.00]右上角点击「Win7 诊断」查看 OpenGL 与 libmpv 实时状态
[00:20.00]Click 'Win7 Diagnostics' in the titlebar for live GL/mpv status
[00:28.00]支持悬浮伸缩进度条、倍速调节、音量增益与播放列表抽屉
[00:28.00]Scrub bar, speed selector, volume boost & playlist drawer included
",
    },
    DemoTrack {
        title: "星云脉冲 (Acoustic Violet Pulse)",
        artist: "Obsidian Synth Ensemble",
        album: "Midnight Framebuffer",
        spec_badge: "WAV 32-bit / 48kHz",
        duration_sec: 182.0,
        palette: AudioBackdropPalette {
            base_top: (36, 24, 58),
            base_bottom: (14, 12, 26),
            primary_glow: (132, 96, 214),
            secondary_glow: (76, 102, 186),
            accent_bloom: (106, 88, 198),
        },
        cover_accent: (168, 126, 255),
        cover_secondary: (46, 30, 82),
        lyrics_lrc: "\
[00:00.00]纯 Rust 即时模式 GPU 渲染 · 内存占用极低
[00:00.00]Pure-Rust OpenGL GPU UI with tiny memory footprint
[00:07.00]libmpv vo=libmpv 渲染上下文直接绘制到共享帧缓冲
[00:07.00]libmpv Render API composites straight into the shared FBO
[00:15.00]同一套代码同时运行在 Windows 7 / 10 / 11 / macOS / Linux
[00:15.00]One unified UI shell across Win7, Win10, Win11, macOS & Linux
[00:24.00]现在可以拖入你的视频或音乐文件亲自测试啦
[00:24.00]Drag and drop your own videos or lossless music to test!
",
    },
];

pub fn parse_demo_lyrics(track: &DemoTrack) -> LyricDocument {
    parse_lyrics_str(track.lyrics_lrc, "lrc")
}

/// Synthesize a crisp 256×256 procedural vinyl/album cover artwork for built-in demo tracks.
pub fn synthesize_demo_cover(accent: (u8, u8, u8), secondary: (u8, u8, u8)) -> ColorImage {
    const N: usize = 256;
    let mut rgba = vec![0u8; N * N * 4];
    let cx = N as f32 * 0.5;
    let cy = N as f32 * 0.5;
    for y in 0..N {
        for x in 0..N {
            let u = x as f32 / N as f32;
            let v = y as f32 / N as f32;
            let dx = (x as f32 - cx) / (N as f32 * 0.5);
            let dy = (y as f32 - cy) / (N as f32 * 0.5);
            let dist = dx.hypot(dy);

            let bg_t = (u * 0.6 + v * 0.4).clamp(0.0, 1.0);
            let mut r = secondary.0 as f32 * (0.45 + 0.55 * (1.0 - bg_t)) + accent.0 as f32 * 0.22 * (1.0 - dist.min(1.0));
            let mut g = secondary.1 as f32 * (0.45 + 0.55 * (1.0 - bg_t)) + accent.1 as f32 * 0.22 * (1.0 - dist.min(1.0));
            let mut b = secondary.2 as f32 * (0.45 + 0.55 * (1.0 - bg_t)) + accent.2 as f32 * 0.22 * (1.0 - dist.min(1.0));

            // Stylized matte vinyl disc in center
            if dist < 0.78 {
                let groove = ((dist * 54.0).sin() * 0.5 + 0.5) * 10.0;
                let sheen = ((dx * 0.7 - dy * 0.7).abs()).powf(3.0) * 28.0;
                r = 16.0 + groove + sheen * (accent.0 as f32 / 255.0);
                g = 18.0 + groove + sheen * (accent.1 as f32 / 255.0);
                b = 24.0 + groove + sheen * (accent.2 as f32 / 255.0);
                if (dist - 0.78).abs() < 0.015 {
                    r += accent.0 as f32 * 0.35;
                    g += accent.1 as f32 * 0.35;
                    b += accent.2 as f32 * 0.35;
                }
            }
            // Center label
            if dist < 0.28 {
                let label_t = (dist / 0.28).clamp(0.0, 1.0);
                r = accent.0 as f32 * (1.0 - 0.35 * label_t);
                g = accent.1 as f32 * (1.0 - 0.35 * label_t);
                b = accent.2 as f32 * (1.0 - 0.35 * label_t);
            }
            // Spindle hole
            if dist < 0.06 {
                r = 12.0;
                g = 14.0;
                b = 20.0;
            }

            let idx = (y * N + x) * 4;
            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = 255;
        }
    }
    ColorImage::from_rgba_unmultiplied([N, N], &rgba)
}
