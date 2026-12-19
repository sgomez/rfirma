use super::{arrived, watch};

#[test]
fn the_first_ctrl_c_is_noted_and_the_process_goes_on() {
    watch();

    // SAFETY: raise solo manda SIGINT a este proceso, que ya lo atiende.
    assert_eq!(unsafe { libc::raise(libc::SIGINT) }, 0);

    assert!(arrived());
}
