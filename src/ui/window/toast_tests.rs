use super::*;
use crate::core::types::{ToastAction, ToastInfo};
use std::time::{Duration, Instant};

fn toast(message: &str, action: Option<ToastAction>, duration: Duration) -> ToastInfo {
    ToastInfo {
        id: 1,
        message: message.to_string(),
        action,
        created_at: Instant::now(),
        duration,
    }
}

#[test]
fn test_toasts_rendering_when_empty_and_non_empty() {
    let mut state = KglanceState::default();
    {
        let _empty = toasts(&state);
    }

    state
        .toasts
        .push(toast("Copied!", None, Duration::from_secs(2)));
    state.toasts.push(toast(
        "Moved file to trash",
        Some(ToastAction::UndoTrash),
        Duration::from_secs(8),
    ));

    let _non_empty = toasts(&state);
}

#[test]
fn test_progress_portions_empty_for_expired_toast() {
    let mut expired = toast("Expired", None, Duration::from_secs(2));
    expired.created_at = Instant::now() - Duration::from_secs(10);

    assert_eq!(progress_portions(&expired), (0, PROGRESS_PORTIONS));
}

#[test]
fn test_progress_portions_empty_for_zero_duration() {
    let toast = toast("Instant", None, Duration::ZERO);

    assert_eq!(progress_portions(&toast), (0, PROGRESS_PORTIONS));
}

#[test]
fn test_progress_portions_full_for_fresh_long_lived_toast() {
    let toast = toast("Fresh", None, Duration::from_secs(3600));

    assert_eq!(progress_portions(&toast), (PROGRESS_PORTIONS, 0));
}
