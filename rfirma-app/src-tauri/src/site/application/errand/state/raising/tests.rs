use super::*;

#[test]
fn the_window_is_brought_forward_every_thirty_seconds_at_most_by_default() {
    let live = LiveErrand::default();

    assert_eq!(crate::lock(&live.raising).interval.as_secs(), 30);
}
