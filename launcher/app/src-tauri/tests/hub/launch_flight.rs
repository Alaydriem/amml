use amml_launcher_app_lib::hub::{LaunchFlight, LaunchStart};
use std::time::Duration;

#[test]
fn a_flight_past_its_limit_is_dropped_and_its_ticket_ends_no_later_one() {
    let flights = LaunchFlight::new(Duration::ZERO);
    let LaunchStart::Started(first) = flights.start("Play") else { panic!("no flight") };

    assert!(flights.expire());
    assert!(!flights.contains("Play"));

    assert!(matches!(flights.start("Play"), LaunchStart::Started(_)));
    flights.finish("Play", first);
    assert!(flights.contains("Play"));
}

#[test]
fn a_flight_past_the_capacity_is_refused() {
    let flights = LaunchFlight::new(Duration::from_secs(60));
    for at in 0..LaunchFlight::CAPACITY {
        assert!(matches!(flights.start(&format!("i{at}")), LaunchStart::Started(_)));
    }

    assert_eq!(flights.start("one more"), LaunchStart::Full);
    // an instance that starts already is in flight, also when there is no room
    assert_eq!(flights.start("i0"), LaunchStart::InFlight);
}
