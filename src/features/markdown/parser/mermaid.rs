use std::fs;
use std::process::Command;
use std::sync::{Arc, LazyLock};
use tempfile::NamedTempFile;

use super::{Block, MarkdownParser};
use crate::core::config::MermaidRenderer;
use crate::{log_debug, log_error, log_info};

use std::path::PathBuf;
use std::time::Duration;

static GLOBAL_FONT_DATABASE: LazyLock<Arc<resvg::usvg::fontdb::Database>> = LazyLock::new(|| {
    let mut font_database = resvg::usvg::fontdb::Database::new();
    font_database.load_system_fonts();
    Arc::new(font_database)
});

static MMDC_SEMAPHORE: LazyLock<std::sync::Mutex<()>> = LazyLock::new(|| std::sync::Mutex::new(()));

static MMDC_AVAILABLE: LazyLock<bool> = LazyLock::new(|| {
    Command::new("mmdc")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
});

static PELE_SEMAPHORE: LazyLock<std::sync::Mutex<()>> = LazyLock::new(|| std::sync::Mutex::new(()));

static PELE_AVAILABLE: LazyLock<bool> = LazyLock::new(|| {
    Command::new("pele")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MermaidTheme {
    Light,
    Dark,
}

impl MermaidTheme {
    #[must_use]
    pub const fn from_is_dark(is_dark: bool) -> Self {
        if is_dark { Self::Dark } else { Self::Light }
    }

    const fn cache_tag(self) -> &'static [u8] {
        match self {
            Self::Light => b"theme:light",
            Self::Dark => b"theme:dark",
        }
    }
}

#[must_use]
pub fn is_mmdc_available() -> bool {
    *MMDC_AVAILABLE
}

#[must_use]
pub fn is_pele_available() -> bool {
    *PELE_AVAILABLE
}

fn mermaid_cache_path(
    diagram_code: &str,
    background_color: Option<resvg::tiny_skia::Color>,
    mermaid_theme: MermaidTheme,
) -> Option<PathBuf> {
    let mut hasher = md5::Context::new();
    hasher.consume(diagram_code.as_bytes());
    hasher.consume(mermaid_theme.cache_tag());
    if let Some(c) = background_color {
        hasher.consume([
            (c.red() * 255.0) as u8,
            (c.green() * 255.0) as u8,
            (c.blue() * 255.0) as u8,
            (c.alpha() * 255.0) as u8,
        ]);
    } else {
        hasher.consume(b"transparent");
    }
    let digest = hasher.finalize();
    let hash_hex = format!("{:x}", digest);

    let cache_dir = dirs::cache_dir()?.join("kglance").join("mermaid");
    let _ = fs::create_dir_all(&cache_dir);
    Some(cache_dir.join(format!("{}.png", hash_hex)))
}

impl MarkdownParser {
    pub fn render_mermaid_blocks(
        blocks: &mut [Block],
        renderer: MermaidRenderer,
        mermaid_theme: MermaidTheme,
    ) {
        for block in blocks {
            if let Block::Mermaid { lines, rendered } = block
                && rendered.is_none()
            {
                let diagram_code = lines.join("\n");
                *rendered = render_mermaid_to_png(&diagram_code, None, renderer, mermaid_theme);
            }
        }
    }
}

pub fn render_mermaid_to_png(
    diagram_code: &str,
    background_color: Option<resvg::tiny_skia::Color>,
    renderer: MermaidRenderer,
    mermaid_theme: MermaidTheme,
) -> Option<Vec<u8>> {
    let cache_file = mermaid_cache_path(diagram_code, background_color, mermaid_theme);
    if let Some(ref path) = cache_file
        && let Ok(cached_bytes) = fs::read(path)
        && !cached_bytes.is_empty()
    {
        log_debug!("Mermaid disk cache hit ({} bytes)", cached_bytes.len());
        return Some(cached_bytes);
    }

    let rendered_png = match renderer {
        MermaidRenderer::MermaidCli if *MMDC_AVAILABLE => {
            if let Some(png) =
                render_mermaid_by_mermaid_cli(diagram_code, background_color, mermaid_theme)
            {
                Some(png)
            } else {
                log_error!("mmdc rendering failed, falling back to mmdr");
                render_mermaid_via_rust(diagram_code, background_color, mermaid_theme)
            }
        }
        MermaidRenderer::Pele if *PELE_AVAILABLE => {
            if let Some(png) = render_mermaid_by_pele(diagram_code, background_color, mermaid_theme)
            {
                Some(png)
            } else {
                log_error!("pele rendering failed, falling back to mmdr");
                render_mermaid_via_rust(diagram_code, background_color, mermaid_theme)
            }
        }
        _ => render_mermaid_via_rust(diagram_code, background_color, mermaid_theme),
    };

    if let (Some(bytes), Some(path)) = (&rendered_png, &cache_file) {
        let _ = fs::write(path, bytes);
    }

    rendered_png
}

fn render_mermaid_via_rust(
    diagram_code: &str,
    background_color: Option<resvg::tiny_skia::Color>,
    mermaid_theme: MermaidTheme,
) -> Option<Vec<u8>> {
    log_debug!(
        "Rendering Mermaid diagram via Rust engine ({} bytes, {:?})",
        diagram_code.len(),
        mermaid_theme
    );

    let render_options = match mermaid_theme {
        MermaidTheme::Light => mermaid_rs_renderer::RenderOptions::modern(),
        MermaidTheme::Dark => mermaid_rs_renderer::RenderOptions {
            theme: mermaid_rs_renderer::Theme::dark(),
            layout: mermaid_rs_renderer::LayoutConfig::default(),
        },
    };
    let mut svg_content =
        mermaid_rs_renderer::render_with_options(diagram_code, render_options).ok()?;

    make_background_transparent(&mut svg_content);

    let render_tree = parse_svg_tree(&svg_content)?;
    let png_bytes = rasterize_svg_to_png(&render_tree, background_color)?;

    if png_bytes.is_empty() {
        log_error!("Generated PNG is empty");
        return None;
    }

    log_debug!("Mermaid render succeeded ({} bytes PNG)", png_bytes.len());

    Some(png_bytes)
}

fn color_to_hex(color: resvg::tiny_skia::Color) -> String {
    const COLOR_CHANNEL_MAX: f32 = 255.0;
    let red = (color.red() * COLOR_CHANNEL_MAX) as u8;
    let green = (color.green() * COLOR_CHANNEL_MAX) as u8;
    let blue = (color.blue() * COLOR_CHANNEL_MAX) as u8;
    let alpha = color.alpha();

    if alpha < 1.0 {
        let alpha_byte = (alpha * COLOR_CHANNEL_MAX) as u8;
        format!("#{:02x}{:02x}{:02x}{:02x}", red, green, blue, alpha_byte)
    } else {
        format!("#{:02x}{:02x}{:02x}", red, green, blue)
    }
}

fn build_mermaid_cli_command(
    input_path: &std::path::Path,
    output_path: &std::path::Path,
    background_color: Option<resvg::tiny_skia::Color>,
    mermaid_theme: MermaidTheme,
) -> Command {
    const MERMAID_CLI_BINARY: &str = "mmdc";
    const TRANSPARENT_COLOR: &str = "transparent";
    let mut command = Command::new(MERMAID_CLI_BINARY);
    command.arg("-i").arg(input_path).arg("-o").arg(output_path);

    let background = background_color
        .map(color_to_hex)
        .unwrap_or_else(|| TRANSPARENT_COLOR.to_string());

    let cli_theme = match mermaid_theme {
        MermaidTheme::Light => "default",
        MermaidTheme::Dark => "dark",
    };

    command.arg("-b").arg(background).arg("-t").arg(cli_theme);
    command
}

fn render_mermaid_by_mermaid_cli(
    diagram_code: &str,
    background_color: Option<resvg::tiny_skia::Color>,
    mermaid_theme: MermaidTheme,
) -> Option<Vec<u8>> {
    const INPUT_EXTENSION: &str = ".mmd";
    const OUTPUT_EXTENSION: &str = ".png";
    const TIMEOUT: Duration = Duration::from_millis(15000);

    let _lock = MMDC_SEMAPHORE.lock().ok()?;

    crate::log_info!("Attempting to render Mermaid diagram via mermaid-cli (mmdc)");

    let input_file = NamedTempFile::with_suffix(INPUT_EXTENSION).ok()?;
    fs::write(input_file.path(), diagram_code).ok()?;

    let output_file = NamedTempFile::with_suffix(OUTPUT_EXTENSION).ok()?;
    let output_path = output_file.path().to_path_buf();

    let mut command = build_mermaid_cli_command(
        input_file.path(),
        &output_path,
        background_color,
        mermaid_theme,
    );
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|err| {
            log_error!("Failed to spawn mmdc process: {:?}", err);
            err
        })
        .ok()?;

    let start_time = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start_time.elapsed() >= TIMEOUT {
                    log_error!(
                        "mmdc process timed out after {:?}, killing process to prevent leak",
                        TIMEOUT
                    );
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                log_error!("Error waiting for mmdc process: {:?}", e);
                let _ = child.kill();
                break None;
            }
        }
    };

    let exit_status = status?;
    if !exit_status.success() {
        let mut stderr = String::new();
        if let Some(mut err_pipe) = child.stderr.take() {
            use std::io::Read;
            let _ = err_pipe.read_to_string(&mut stderr);
        }
        log_error!(
            "Failed to render Mermaid diagram via mmdc CLI (exit code {:?}): {}",
            exit_status.code(),
            stderr.trim()
        );
        return None;
    }

    let bytes = fs::read(&output_path).ok()?;
    crate::log_info!(
        "Successfully rendered Mermaid via mmdc CLI ({} bytes)",
        bytes.len()
    );
    Some(bytes)
}

fn render_mermaid_by_pele(
    diagram_code: &str,
    background_color: Option<resvg::tiny_skia::Color>,
    mermaid_theme: MermaidTheme,
) -> Option<Vec<u8>> {
    const TIMEOUT: Duration = Duration::from_millis(15000);

    let _lock = PELE_SEMAPHORE.lock().ok()?;

    log_info!("Attempting to render Mermaid diagram via pele");

    let theme = match mermaid_theme {
        MermaidTheme::Light => "light",
        MermaidTheme::Dark => "dark",
    };

    let mut command = Command::new("pele");
    command.arg("render").arg("--theme").arg(theme).arg("-");
    command.stdin(std::process::Stdio::piped());
    command.stdout(std::process::Stdio::piped());
    command.stderr(std::process::Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|err| {
            log_error!("Failed to spawn pele process: {:?}", err);
            err
        })
        .ok()?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        if let Err(err) = stdin.write_all(diagram_code.as_bytes()) {
            log_error!("Failed to write diagram to pele stdin: {:?}", err);
            let _ = child.kill();
            return None;
        }
    }

    let start_time = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start_time.elapsed() >= TIMEOUT {
                    log_error!(
                        "pele process timed out after {:?}, killing process to prevent leak",
                        TIMEOUT
                    );
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                log_error!("Error waiting for pele process: {:?}", e);
                let _ = child.kill();
                break None;
            }
        }
    };

    let exit_status = status?;
    if !exit_status.success() {
        let mut stderr = String::new();
        if let Some(mut err_pipe) = child.stderr.take() {
            use std::io::Read;
            let _ = err_pipe.read_to_string(&mut stderr);
        }
        log_error!(
            "Failed to render Mermaid diagram via pele (exit code {:?}): {}",
            exit_status.code(),
            stderr.trim()
        );
        return None;
    }

    let mut svg_output = String::new();
    if let Some(mut out_pipe) = child.stdout.take() {
        use std::io::Read;
        out_pipe.read_to_string(&mut svg_output).ok()?;
    }

    if svg_output.trim().is_empty() {
        log_error!("pele returned empty output");
        return None;
    }

    let render_tree = parse_svg_tree(&svg_output)?;
    let png_bytes = rasterize_svg_to_png(&render_tree, background_color)?;

    if png_bytes.is_empty() {
        log_error!("Rasterized pele PNG is empty");
        return None;
    }

    log_info!(
        "Successfully rendered Mermaid via pele ({} bytes)",
        png_bytes.len()
    );
    Some(png_bytes)
}

fn make_background_transparent(svg: &mut String) {
    let Some(svg_start) = svg.find("<svg") else {
        return;
    };
    let Some(rect_offset) = svg[svg_start..].find("<rect") else {
        return;
    };

    let rect_start = svg_start + rect_offset;
    let Some(rect_end) = svg[rect_start..].find('>') else {
        return;
    };

    let rect_tag = &svg[rect_start..rect_start + rect_end];
    let white_fill_patterns = ["fill=\"#FFFFFF\"", "fill=\"#ffffff\"", "fill=\"white\""];

    for fill_pattern in white_fill_patterns {
        if let Some(fill_pos) = rect_tag.find(fill_pattern) {
            let start = rect_start + fill_pos;
            let end = start + fill_pattern.len();
            svg.replace_range(start..end, "fill=\"none\"");
            break;
        }
    }
}

pub(crate) fn parse_svg_tree(svg_content: &str) -> Option<resvg::usvg::Tree> {
    let options = resvg::usvg::Options {
        fontdb: GLOBAL_FONT_DATABASE.clone(),
        ..Default::default()
    };

    resvg::usvg::Tree::from_str(svg_content, &options).ok()
}

fn rasterize_svg_to_png(
    render_tree: &resvg::usvg::Tree,
    background_color: Option<resvg::tiny_skia::Color>,
) -> Option<Vec<u8>> {
    // Render at 3.0x scale (Hi-DPI) so diagrams stay ultra-sharp when zoomed in the lightbox
    const SCALE_FACTOR: f32 = 3.0;

    let base_size = render_tree.size();
    let width = (base_size.width() * SCALE_FACTOR).ceil() as u32;
    let height = (base_size.height() * SCALE_FACTOR).ceil() as u32;

    if width == 0 || height == 0 {
        return None;
    }

    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;

    if let Some(color) = background_color {
        pixmap.fill(color);
    }

    let transform = resvg::usvg::Transform::from_scale(SCALE_FACTOR, SCALE_FACTOR);

    resvg::render(render_tree, transform, &mut pixmap.as_mut());

    pixmap.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::Color;
    use std::path::Path;
    use std::process::Command;

    fn is_mmdc_installed() -> bool {
        Command::new("mmdc")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    #[test]
    fn test_color_to_hex_opaque() {
        let color = Color::from_rgba8(255, 0, 128, 255);
        assert_eq!(color_to_hex(color), "#ff0080");
    }

    #[test]
    fn test_color_to_hex_transparent() {
        let color = Color::from_rgba8(255, 0, 128, 127);
        assert_eq!(color_to_hex(color), "#ff00807f");
    }

    #[test]
    fn test_color_to_hex_black_and_white() {
        let white = Color::from_rgba8(255, 255, 255, 255);
        let black = Color::from_rgba8(0, 0, 0, 255);

        assert_eq!(color_to_hex(white), "#ffffff");
        assert_eq!(color_to_hex(black), "#000000");
    }

    #[test]
    fn test_build_mermaid_cli_command_with_color() {
        let input_path = Path::new("/tmp/input.mmd");
        let output_path = Path::new("/tmp/output.png");
        let bg_color = Color::from_rgba8(255, 255, 255, 255);

        let command =
            build_mermaid_cli_command(input_path, output_path, Some(bg_color), MermaidTheme::Light);
        let program = command.get_program().to_string_lossy();
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();

        assert_eq!(program, "mmdc");
        assert_eq!(
            args,
            vec![
                "-i",
                "/tmp/input.mmd",
                "-o",
                "/tmp/output.png",
                "-b",
                "#ffffff",
                "-t",
                "default"
            ]
        );
    }

    #[test]
    fn test_build_mermaid_cli_command_without_color() {
        let input_path = Path::new("/tmp/input.mmd");
        let output_path = Path::new("/tmp/output.png");

        let command = build_mermaid_cli_command(input_path, output_path, None, MermaidTheme::Dark);
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();

        assert_eq!(
            args,
            vec![
                "-i",
                "/tmp/input.mmd",
                "-o",
                "/tmp/output.png",
                "-b",
                "transparent",
                "-t",
                "dark"
            ]
        );
    }

    #[test]
    fn test_render_mermaid_by_mermaid_cli() {
        if !is_mmdc_installed() {
            eprintln!("Skipping test: `mmdc` CLI is not installed.");
            return;
        }

        let diagram = "graph TD;\n    A-->B;";
        let result = render_mermaid_by_mermaid_cli(diagram, None, MermaidTheme::Light);

        assert!(result.is_some());
        assert!(!result.unwrap().is_empty());
    }

    #[test]
    fn test_render_mermaid_to_png_prefer_cli_fallback() {
        let diagram = "graph TD;\n    A-->B;";
        let result = render_mermaid_to_png(
            diagram,
            None,
            MermaidRenderer::MermaidCli,
            MermaidTheme::Light,
        );

        assert!(
            result.is_some(),
            "should succeed either via mmdc or fallback to mmdr"
        );
        assert!(!result.unwrap().is_empty());
    }

    #[test]
    fn test_render_mermaid_to_png_pele_fallback() {
        let diagram = "graph TD;\n    A-->B;";
        let result =
            render_mermaid_to_png(diagram, None, MermaidRenderer::Pele, MermaidTheme::Light);

        assert!(
            result.is_some(),
            "should succeed either via pele or fallback to mmdr"
        );
        assert!(!result.unwrap().is_empty());
    }

    #[test]
    fn test_render_mermaid_to_png_mmdr() {
        let diagram = "graph TD;\n    A-->B;";
        let light =
            render_mermaid_to_png(diagram, None, MermaidRenderer::Mmdr, MermaidTheme::Light);
        let dark = render_mermaid_to_png(diagram, None, MermaidRenderer::Mmdr, MermaidTheme::Dark);

        assert!(light.is_some(), "should succeed via mmdr in light theme");
        assert!(dark.is_some(), "should succeed via mmdr in dark theme");
        assert_ne!(light, dark, "dark and light renders should differ");
    }
}
