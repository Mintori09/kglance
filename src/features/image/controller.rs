use iced::{Point, Size};

use crate::features::image::Angle;
use crate::features::image::camera::Camera;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewerAction {
    Zoom { factor: f32, cursor: Point },
    Pan { dx: f32, dy: f32 },
    RotateRight,
    RotateLeft,
    FlipHorizontal,
    FlipVertical,
    FitToWindow,
    ActualSize,
    Reset,
    DoubleClickZoom,
}

pub struct ViewerController;

impl ViewerController {
    pub const MIN_ZOOM: f32 = 0.1;
    pub const BASE_MAX_ZOOM: f32 = 10.0;
    const MAX_RENDERED_DIMENSION: f32 = 16_384.0;

    fn effective_size(image_size: Size, rotation: Angle) -> Size {
        if rotation.is_perpendicular() {
            Size::new(image_size.height, image_size.width)
        } else {
            image_size
        }
    }

    /// Computes an upper zoom bound that scales with `fit_scale` for small
    /// images (e.g. 32x32 icons/pixel art) while keeping large images capped.
    pub fn max_zoom_for(image_size: Size, viewport: Size, rotation: Angle) -> f32 {
        if image_size.width <= 0.0 || image_size.height <= 0.0 {
            return Self::BASE_MAX_ZOOM;
        }
        let vis = Self::effective_size(image_size, rotation);
        let fit_scale = (viewport.width / vis.width)
            .min(viewport.height / vis.height)
            .max(1.0);
        let max_dim = vis.width.max(vis.height);
        let dim_limit = (Self::MAX_RENDERED_DIMENSION / max_dim).max(Self::BASE_MAX_ZOOM);
        (fit_scale * 8.0).max(Self::BASE_MAX_ZOOM).min(dim_limit)
    }

    pub fn prepare_camera_for_zoom(
        camera: &mut Camera,
        display_width: u32,
        display_height: u32,
        viewport: Size,
    ) {
        if (camera.zoom - 1.0).abs() < f32::EPSILON
            && camera.offset_x == 0.0
            && camera.offset_y == 0.0
            && display_width > 0
            && display_height > 0
        {
            let (vis_w, vis_h) = if camera.rotation.is_perpendicular() {
                (display_height as f32, display_width as f32)
            } else {
                (display_width as f32, display_height as f32)
            };
            if vis_w > 0.0 && vis_h > 0.0 {
                camera.zoom = (viewport.width / vis_w).min(viewport.height / vis_h);
            }
        }
    }

    pub fn zoom(camera: &mut Camera, factor: f32, cursor: Point, viewport: Size, image_size: Size) {
        let old_zoom = camera.zoom;
        let max_zoom = Self::max_zoom_for(image_size, viewport, camera.rotation);
        let new_zoom = (old_zoom * factor).clamp(Self::MIN_ZOOM, max_zoom);

        let vp_cx = viewport.width / 2.0;
        let vp_cy = viewport.height / 2.0;

        let img_x = (cursor.x - vp_cx - camera.offset_x) / old_zoom;
        let img_y = (cursor.y - vp_cy - camera.offset_y) / old_zoom;

        camera.zoom = new_zoom;
        camera.offset_x = cursor.x - vp_cx - img_x * new_zoom;
        camera.offset_y = cursor.y - vp_cy - img_y * new_zoom;
    }

    pub fn zoom_step(
        camera: &mut Camera,
        direction: f32,
        display_width: u32,
        display_height: u32,
        viewport: Size,
    ) {
        const ZOOM_STEP: f32 = 0.2;
        Self::prepare_camera_for_zoom(camera, display_width, display_height, viewport);
        let image_size = Size::new(display_width as f32, display_height as f32);
        let max_zoom = Self::max_zoom_for(image_size, viewport, camera.rotation);
        let step = ZOOM_STEP * camera.zoom.max(1.0);
        camera.zoom = (camera.zoom + direction * step).clamp(Self::MIN_ZOOM, max_zoom);
    }

    pub fn pan(camera: &mut Camera, dx: f32, dy: f32) {
        camera.offset_x += dx;
        camera.offset_y += dy;
    }

    pub fn rotate_right(camera: &mut Camera) {
        camera.rotation.rotate_clockwise_90();
    }

    pub fn rotate_left(camera: &mut Camera) {
        camera.rotation.rotate_counter_clockwise_90();
    }

    pub fn flip_horizontal(camera: &mut Camera) {
        camera.flip.0 = !camera.flip.0;
    }

    pub fn flip_vertical(camera: &mut Camera) {
        camera.flip.1 = !camera.flip.1;
    }

    pub fn fit_to_window(camera: &mut Camera, viewport: Size, image_size: Size) {
        if image_size.width == 0.0 || image_size.height == 0.0 {
            return;
        }
        let (vis_w, vis_h) = if camera.rotation.is_perpendicular() {
            (image_size.height, image_size.width)
        } else {
            (image_size.width, image_size.height)
        };
        camera.zoom = (viewport.width / vis_w).min(viewport.height / vis_h);
        camera.offset_x = 0.0;
        camera.offset_y = 0.0;
    }

    pub fn actual_size(camera: &mut Camera) {
        camera.zoom = 1.0;
        camera.offset_x = 0.0;
        camera.offset_y = 0.0;
    }

    pub fn reset(camera: &mut Camera) {
        camera.zoom = 1.0;
        camera.offset_x = 0.0;
        camera.offset_y = 0.0;
        camera.rotation = Angle::ZERO;
        camera.flip = (false, false);
    }

    pub fn double_click_zoom(camera: &mut Camera, viewport: Size, image_size: Size) {
        let (vis_w, vis_h) = if camera.rotation.is_perpendicular() {
            (image_size.height, image_size.width)
        } else {
            (image_size.width, image_size.height)
        };
        let fit_zoom = (viewport.width / vis_w).min(viewport.height / vis_h);
        if (camera.zoom - fit_zoom).abs() < 0.01 {
            camera.zoom = 1.0;
        } else if (camera.zoom - 1.0).abs() < 0.01 {
            camera.zoom = 2.0;
        } else {
            Self::fit_to_window(camera, viewport, image_size);
        }
        camera.offset_x = 0.0;
        camera.offset_y = 0.0;
    }

    pub fn apply(action: ViewerAction, camera: &mut Camera, viewport: Size, image_size: Size) {
        match action {
            ViewerAction::Zoom { factor, cursor } => {
                Self::zoom(camera, factor, cursor, viewport, image_size);
            }
            ViewerAction::Pan { dx, dy } => {
                Self::pan(camera, dx, dy);
            }
            ViewerAction::RotateRight => {
                Self::rotate_right(camera);
            }
            ViewerAction::RotateLeft => {
                Self::rotate_left(camera);
            }
            ViewerAction::FlipHorizontal => {
                Self::flip_horizontal(camera);
            }
            ViewerAction::FlipVertical => {
                Self::flip_vertical(camera);
            }
            ViewerAction::FitToWindow => {
                Self::fit_to_window(camera, viewport, image_size);
            }
            ViewerAction::ActualSize => {
                Self::actual_size(camera);
            }
            ViewerAction::Reset => {
                Self::reset(camera);
            }
            ViewerAction::DoubleClickZoom => {
                Self::double_click_zoom(camera, viewport, image_size);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewer_controller_prepare_camera_for_zoom() {
        let mut camera = Camera::new();
        let viewport = Size::new(1000.0, 500.0);
        ViewerController::prepare_camera_for_zoom(&mut camera, 2000, 1000, viewport);
        // visual_w = 2000, visual_h = 1000. fit = min(1000/2000, 500/1000) = 0.5
        assert!((camera.zoom - 0.5).abs() < f32::EPSILON);

        // If zoom is already non-default or offset is non-zero, it should NOT reset zoom
        camera.zoom = 1.2;
        ViewerController::prepare_camera_for_zoom(&mut camera, 2000, 1000, viewport);
        assert!((camera.zoom - 1.2).abs() < f32::EPSILON);
    }

    #[test]
    fn test_viewer_controller_rotate_and_flip() {
        let mut camera = Camera::new();
        assert_eq!(camera.rotation, Angle::ZERO);
        assert_eq!(camera.flip, (false, false));

        ViewerController::rotate_right(&mut camera);
        assert_eq!(camera.rotation.to_degrees().round(), 90.0);

        ViewerController::rotate_left(&mut camera);
        assert_eq!(camera.rotation.to_degrees().round(), 0.0);

        ViewerController::flip_horizontal(&mut camera);
        assert_eq!(camera.flip, (true, false));

        ViewerController::flip_vertical(&mut camera);
        assert_eq!(camera.flip, (true, true));

        ViewerController::reset(&mut camera);
        assert_eq!(camera.rotation, Angle::ZERO);
        assert_eq!(camera.flip, (false, false));
    }

    #[test]
    fn test_small_image_zoom_not_clamped_below_fit_scale() {
        let mut camera = Camera::new();
        let viewport = Size::new(800.0, 600.0);
        let image_size = Size::new(32.0, 32.0);
        ViewerController::prepare_camera_for_zoom(&mut camera, 32, 32, viewport);
        let fit_zoom = camera.zoom;
        assert!((fit_zoom - 18.75).abs() < f32::EPSILON);

        ViewerController::zoom(
            &mut camera,
            1.25,
            Point::new(400.0, 300.0),
            viewport,
            image_size,
        );
        assert!(
            camera.zoom > fit_zoom,
            "expected zoom ({}) to exceed fit_zoom ({fit_zoom})",
            camera.zoom
        );
    }

    #[test]
    fn test_max_zoom_for_accounts_for_perpendicular_rotation() {
        let viewport = Size::new(800.0, 400.0);
        let image_size = Size::new(40.0, 20.0);

        // Unrotated: fit_scale = min(800/40, 400/20) = 20.0 -> max_zoom = 160.0
        let unrotated = ViewerController::max_zoom_for(image_size, viewport, Angle::ZERO);
        assert!((unrotated - 160.0).abs() < f32::EPSILON);

        // Rotated 90°: visual size is 20x40 -> fit_scale = min(800/20, 400/40) = 10.0 -> max_zoom = 80.0
        let rotated =
            ViewerController::max_zoom_for(image_size, viewport, Angle::from_degrees(90.0));
        assert!((rotated - 80.0).abs() < f32::EPSILON);
    }
}
