//! Renders a single SVG source into a macOS `.iconset` directory (`16..512px` `@1x`/`@2x` PNGs)
//! using the workspace's `resvg` + `tiny-skia` pipeline (1:1 parity with Windows `build.rs`).

use anyhow::{Context, Result, bail};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const BASE_SIZES: &[u32] = &[16, 32, 128, 256, 512];

fn render_png(tree: &usvg::Tree, size: u32, out_path: &Path) -> Result<()> {
    let svg_size = tree.size();
    let mut pixmap = tiny_skia::Pixmap::new(size, size).context("failed to allocate pixmap")?;
    let tx = tiny_skia::Transform::from_scale(
        size as f32 / svg_size.width(),
        size as f32 / svg_size.height(),
    );
    resvg::render(tree, tx, &mut pixmap.as_mut());
    let png = pixmap.encode_png().context("failed to encode PNG")?;
    fs::write(out_path, png).with_context(|| format!("failed to write {}", out_path.display()))?;
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(svg_arg) = args.next() else {
        bail!("usage: render_iconset <input.svg> <output.iconset>");
    };
    let Some(out_arg) = args.next() else {
        bail!("usage: render_iconset <input.svg> <output.iconset>");
    };

    let svg_path = PathBuf::from(svg_arg);
    let out_dir = PathBuf::from(out_arg);
    fs::create_dir_all(&out_dir)
        .with_context(|| format!("failed to create {}", out_dir.display()))?;

    let svg_bytes =
        fs::read(&svg_path).with_context(|| format!("failed to read {}", svg_path.display()))?;
    let opts = usvg::Options::default();
    let tree = usvg::Tree::from_data(&svg_bytes, &opts, &usvg::Resolvers::default())
        .with_context(|| format!("failed to parse SVG {}", svg_path.display()))?;

    for &sz in BASE_SIZES {
        let sz2 = sz * 2;
        render_png(&tree, sz, &out_dir.join(format!("icon_{sz}x{sz}.png")))?;
        render_png(&tree, sz2, &out_dir.join(format!("icon_{sz}x{sz}@2x.png")))?;
    }
    Ok(())
}
