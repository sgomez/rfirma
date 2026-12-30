use super::*;

const USER_CANCELED: i32 = -128;

/// Los intentos que hace y en qué acaba, si el primero da `first` y los demás salen bien.
fn attempts_after(first: i32, a_listing_overlaps: bool) -> (u32, i32) {
    let dialogs = Dialogs::new();
    let mut attempts = 0;
    let status = dialogs.able_to_ask(|| {
        attempts += 1;
        if a_listing_overlaps {
            drop(dialogs.turned_off().expect("se apagan"));
        }
        if attempts == 1 {
            first
        } else {
            0
        }
    });
    (attempts, status)
}

#[test]
fn a_refusal_while_a_listing_had_the_dialogs_off_is_tried_again() {
    assert_eq!(attempts_after(AUTH_FAILED, true), (2, 0));
    assert_eq!(attempts_after(INTERACTION_NOT_ALLOWED, true), (2, 0));
}

#[test]
fn a_refusal_with_the_dialogs_on_stands() {
    assert_eq!(attempts_after(AUTH_FAILED, false), (1, AUTH_FAILED));
}

#[test]
fn a_person_who_cancels_is_not_asked_again() {
    assert_eq!(attempts_after(USER_CANCELED, true), (1, USER_CANCELED));
}
