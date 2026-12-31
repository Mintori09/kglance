pub use kglance_media_view::image::animation::{
    AnimatedGif, AnimatedGifFrame, decode_animated_gif, is_gif,
};

#[derive(Clone, Debug)]
pub struct DecodedImagePayload {
    pub handle: iced::widget::image::Handle,
    pub width: u32,
    pub height: u32,
    pub animated_gif: Option<std::sync::Arc<AnimatedGif>>,
}

pub fn decode_image_bytes(bytes: Vec<u8>) -> Option<DecodedImagePayload> {
    if is_gif(&bytes)
        && let Some(anim) = decode_animated_gif(&bytes)
    {
        if anim.frames.len() > 1 {
            let (w, h) = (anim.width, anim.height);
            let first_handle = anim.frames[0].handle.clone();
            return Some(DecodedImagePayload {
                handle: first_handle,
                width: w,
                height: h,
                animated_gif: Some(std::sync::Arc::new(anim)),
            });
        } else if let Some(frame) = anim.frames.first() {
            return Some(DecodedImagePayload {
                handle: frame.handle.clone(),
                width: anim.width,
                height: anim.height,
                animated_gif: None,
            });
        }
    }

    if let Some((handle, w, h)) = crate::features::image::png_to_rgba_handle_with_size(bytes) {
        return Some(DecodedImagePayload {
            handle,
            width: w,
            height: h,
            animated_gif: None,
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_gif() {
        assert!(is_gif(b"GIF89a\x01\x00\x01\x00"));
        assert!(is_gif(b"GIF87a\x01\x00\x01\x00"));
        assert!(!is_gif(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn test_decode_animated_gif() {
        use image::codecs::gif::GifEncoder;
        use image::{Delay, Frame, RgbaImage};

        let mut buf = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut buf);
            let frame1 = Frame::from_parts(
                RgbaImage::new(10, 10),
                0,
                0,
                Delay::from_numer_denom_ms(50, 1),
            );
            let frame2 = Frame::from_parts(
                RgbaImage::new(10, 10),
                0,
                0,
                Delay::from_numer_denom_ms(50, 1),
            );
            encoder.encode_frame(frame1).unwrap();
            encoder.encode_frame(frame2).unwrap();
        }

        let anim = decode_animated_gif(&buf).expect("should decode animated GIF");
        assert_eq!(anim.frames.len(), 2);
        assert_eq!(anim.width, 10);
        assert_eq!(anim.height, 10);
        assert_eq!(anim.total_duration_ms, 100);

        // Frame at 20ms should be frame 0
        let f0 = anim.current_frame(20).expect("frame 0");
        assert_eq!(f0.id(), anim.frames[0].handle.id());

        // Frame at 70ms should be frame 1
        let f1 = anim.current_frame(70).expect("frame 1");
        assert_eq!(f1.id(), anim.frames[1].handle.id());

        // Frame at 120ms (loops back: 120 % 100 = 20) should be frame 0
        let f2 = anim.current_frame(120).expect("frame 0 after loop");
        assert_eq!(f2.id(), anim.frames[0].handle.id());

        let empty = AnimatedGif {
            frames: Vec::new(),
            total_duration_ms: 0,
            width: 0,
            height: 0,
        };
        assert!(empty.current_frame(0).is_none());
        assert!(decode_animated_gif(b"not a gif").is_none());
    }
}
