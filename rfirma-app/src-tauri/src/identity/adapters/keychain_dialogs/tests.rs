use super::*;
use crate::identity::adapters::macos_status::USER_CANCELED;

/// Los intentos que hace y en qué acaba, si solo el primero falla con `first`.
fn attempts_after(first: i32, a_listing_overlaps: bool) -> (u32, Result<(), i32>) {
    let dialogs = Dialogs::new();
    let mut attempts = 0;
    let outcome = dialogs.run_retrying_if_turned_off(|| {
        attempts += 1;
        if a_listing_overlaps {
            drop(dialogs.turned_off().expect("se apagan"));
        }
        if attempts == 1 {
            Err(first)
        } else {
            Ok(())
        }
    });
    (attempts, outcome)
}

#[test]
fn a_refusal_while_a_listing_had_the_dialogs_off_is_tried_again() {
    assert_eq!(attempts_after(AUTH_FAILED, true), (2, Ok(())));
    assert_eq!(attempts_after(INTERACTION_NOT_ALLOWED, true), (2, Ok(())));
}

#[test]
fn a_refusal_with_the_dialogs_on_stands() {
    assert_eq!(attempts_after(AUTH_FAILED, false), (1, Err(AUTH_FAILED)));
}

#[test]
fn a_person_who_cancels_is_not_asked_again() {
    assert_eq!(attempts_after(USER_CANCELED, true), (1, Err(USER_CANCELED)));
}
