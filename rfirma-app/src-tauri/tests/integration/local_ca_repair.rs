//! La espera de la ventana de sede tras instalar la CA local, sobre un canal real (ADR-0005).

use crate::support::site::*;

use rfirma_lib::site::application::errand::{Moment, NoChannel};
use rfirma_lib::site::application::startup::{repair_the_local_ca, HeldChannel, LocalCaReach};

#[test]
fn installing_the_local_ca_gives_up_again_if_no_request_arrives() {
    let site = ASite::launched(LocalCaReach::Nowhere);

    assert_eq!(site.install(), Moment::Waiting);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(Moment::Unreachable(None)));
}

#[test]
fn installing_the_local_ca_after_giving_up_waits_again_and_gives_up_again() {
    let site = ASite::launched(LocalCaReach::NotAnObstacle);
    std::thread::sleep(PAST_THE_THRESHOLD);
    let shown_before = site.window.shown();

    assert_eq!(site.install(), Moment::Waiting);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(Moment::Unreachable(None)));
    assert_eq!(
        site.window.shown(),
        shown_before + 1,
        "la ventana vuelve a enterarse"
    );
}

#[test]
fn a_request_that_arrives_after_installing_keeps_the_errand_going() {
    let site = ASite::launched(LocalCaReach::Nowhere);
    site.install();

    let _client = site.ask_for_a_certificate();
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(a_delivered_moment()));
}

#[test]
fn a_request_that_arrived_before_installing_arms_no_wait() {
    let site = ASite::launched(LocalCaReach::Nowhere);
    let _client = site.ask_for_a_certificate();

    assert_eq!(site.install(), a_delivered_moment());
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(site.live.moment(), Some(a_delivered_moment()));
}

#[test]
fn a_request_that_arrives_while_installing_keeps_its_consent() {
    let site = ASite::launched(LocalCaReach::NotAnObstacle);
    std::thread::sleep(PAST_THE_THRESHOLD);
    assert_eq!(site.live.moment(), Some(Moment::Unreachable(None)));

    let (moment, _client) = site.install_while(|| site.ask_for_a_certificate());
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(moment, a_delivered_moment());
    assert_eq!(site.live.moment(), Some(a_delivered_moment()));
}

#[test]
fn a_repair_without_a_serving_channel_arms_no_wait() {
    let site = ASite::launched(LocalCaReach::Nowhere);

    let moment = repair_the_local_ca(&site.trust(false), &HeldChannel::default(), &site.live);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(moment, Moment::NoChannel(NoChannel::ChannelNotOpened));
    assert_eq!(site.live.moment(), Some(moment));
}

#[test]
fn a_repair_that_reaches_no_store_arms_no_wait() {
    let site = ASite::launched(LocalCaReach::Nowhere);

    let moment = repair_the_local_ca(&site.trust(true), &site.held, &site.live);
    std::thread::sleep(PAST_THE_THRESHOLD);

    assert_eq!(moment, Moment::NoChannel(NoChannel::LocalCaMissing));
    assert_eq!(site.live.moment(), Some(moment));
}
