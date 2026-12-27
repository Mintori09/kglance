use crate::core::KglanceState;
use iced::Task;
use kglance_messages::Model3dMsg;

pub trait Model3dHost {
    fn state_mut(&mut self) -> &mut KglanceState;
}

pub fn handle_model3d_message(
    host: &mut impl Model3dHost,
    msg: Model3dMsg,
) -> Task<kglance_messages::Message> {
    let state = host.state_mut();
    match msg {
        Model3dMsg::Rotate {
            delta_yaw,
            delta_pitch,
        } => {
            state.model3d.yaw += delta_yaw;
            state.model3d.pitch = (state.model3d.pitch + delta_pitch).clamp(
                -std::f32::consts::FRAC_PI_2 + 0.05,
                std::f32::consts::FRAC_PI_2 - 0.05,
            );
            Task::none()
        }
        Model3dMsg::Zoom(factor) => {
            state.model3d.distance = (state.model3d.distance * factor).clamp(
                state.model3d.base_distance * 0.1,
                state.model3d.base_distance * 10.0,
            );
            Task::none()
        }
        Model3dMsg::DragStarted(point) => {
            state.model3d.is_dragging = true;
            state.model3d.last_cursor = Some(point);
            Task::none()
        }
        Model3dMsg::DragMoved(point) => {
            if state.model3d.is_dragging {
                if let Some(last) = state.model3d.last_cursor {
                    let dx = point.x - last.x;
                    let dy = point.y - last.y;
                    state.model3d.yaw += dx * 0.01;
                    state.model3d.pitch = (state.model3d.pitch - dy * 0.01).clamp(
                        -std::f32::consts::FRAC_PI_2 + 0.05,
                        std::f32::consts::FRAC_PI_2 - 0.05,
                    );
                }
                state.model3d.last_cursor = Some(point);
            }
            Task::none()
        }
        Model3dMsg::DragEnded => {
            state.model3d.is_dragging = false;
            state.model3d.last_cursor = None;
            Task::none()
        }
        Model3dMsg::ResetCamera => {
            state.model3d.reset_camera();
            Task::none()
        }
        Model3dMsg::ToggleShading => {
            state.model3d.shading = match state.model3d.shading {
                crate::features::model3d::types::ShadingMode::Smooth => {
                    crate::features::model3d::types::ShadingMode::Flat
                }
                crate::features::model3d::types::ShadingMode::Flat => {
                    crate::features::model3d::types::ShadingMode::Wireframe
                }
                crate::features::model3d::types::ShadingMode::Wireframe => {
                    crate::features::model3d::types::ShadingMode::Smooth
                }
            };
            Task::none()
        }
        Model3dMsg::ToggleAutoRotate => {
            state.model3d.auto_rotate = !state.model3d.auto_rotate;
            Task::none()
        }
        Model3dMsg::ToggleGrid => {
            state.model3d.show_grid = !state.model3d.show_grid;
            Task::none()
        }
        Model3dMsg::Tick => {
            if state.model3d.auto_rotate && !state.model3d.is_dragging {
                state.model3d.yaw += 0.01;
            }
            Task::none()
        }
    }
}
