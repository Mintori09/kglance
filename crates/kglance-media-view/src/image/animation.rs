use image::AnimationDecoder;
use image::codecs::gif::GifDecoder;
use std::io::Cursor;

#[derive(Clone, Debug)]
pub struct AnimatedGifFrame {
    pub handle: iced::widget::image::Handle,
    pub delay_ms: u64,
}

#[derive(Clone, Debug)]
pub struct AnimatedGif {
    pub frames: Vec<AnimatedGifFrame>,
    pub total_duration_ms: u64,
    pub width: u32,
    pub height: u32,
}

impl AnimatedGif {
    pub fn current_frame(&self, elapsed_ms: u64) -> Option<&iced::widget::image::Handle> {
        if self.frames.len() <= 1 || self.total_duration_ms == 0 {
            return self.frames.first().map(|f| &f.handle);
        }
        let pos = elapsed_ms % self.total_duration_ms;
        let mut acc = 0;
        for frame in &self.frames {
            acc += frame.delay_ms;
            if pos < acc {
                return Some(&frame.handle);
            }
        }
        self.frames.last().map(|f| &f.handle)
    }
}

pub fn is_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

pub fn decode_animated_gif(bytes: &[u8]) -> Option<AnimatedGif> {
    if !is_gif(bytes) {
        return None;
    }
    // Return None on decode failure so callers can fall back to static image decoding.
    let decoder = GifDecoder::new(Cursor::new(bytes)).ok()?;
    let frames = decoder.into_frames().collect_frames().ok()?;
    if frames.is_empty() {
        return None;
    }

    let first = frames.first()?;
    let (first_w, first_h) = (first.buffer().width(), first.buffer().height());
    let mut total_duration_ms: u64 = 0;
    let mut anim_frames = Vec::with_capacity(frames.len());

    for frame in frames {
        let (num, denom) = frame.delay().numer_denom_ms();
        // Default to 100ms when delay denominator is 0; clamp minimum to 20ms to match browser GIF playback.
        let delay_ms = if denom == 0 {
            100
        } else {
            ((num as u64) / (denom as u64)).max(20)
        };
        total_duration_ms = total_duration_ms.saturating_add(delay_ms);
        let buf = frame.into_buffer();
        let (w, h) = (buf.width(), buf.height());
        let handle = iced::widget::image::Handle::from_rgba(w, h, buf.into_raw());
        anim_frames.push(AnimatedGifFrame { handle, delay_ms });
    }

    Some(AnimatedGif {
        frames: anim_frames,
        total_duration_ms,
        width: first_w,
        height: first_h,
    })
}
