//! Port of `three.js/test/unit/src/core/Clock.tests.js`.

use three_rs::core::Clock;
use three_rs::testing::pin_time;

#[test]
fn instancing() {
    assert!(Clock::default().auto_start);
    let clock = Clock::new(false);
    assert!(!clock.auto_start);
    assert!(!clock.running);
}

#[test]
fn clock_with_performance() {
    pin_time(Some(0.0));
    let mut clock = Clock::new(false);
    clock.start();

    pin_time(Some(123.0));
    assert!((clock.get_elapsed_time() - 0.123).abs() < 1e-12);

    pin_time(Some(223.0));
    assert!((clock.get_elapsed_time() - 0.223).abs() < 1e-12);

    clock.stop();

    pin_time(Some(1223.0));
    assert!(
        (clock.get_elapsed_time() - 0.223).abs() < 1e-12,
        "don't update time if the clock was stopped"
    );
    pin_time(None);
}

/// `getDelta()`'s `autoStart` branch: the first call starts the clock and
/// returns 0; `stop()` turns `autoStart` off for good.
#[test]
fn auto_start_starts_on_the_first_delta() {
    pin_time(Some(1000.0));
    let mut clock = Clock::default();
    assert_eq!(clock.get_delta(), 0.0);
    assert!(clock.running);
    assert_eq!((clock.start_time, clock.old_time), (1000.0, 1000.0));

    pin_time(Some(1500.0));
    assert_eq!(clock.get_delta(), 0.5);
    clock.stop();
    assert!(!clock.running && !clock.auto_start);

    pin_time(Some(2500.0));
    assert_eq!(clock.get_delta(), 0.0);
    clock.start();
    assert_eq!(clock.elapsed_time, 0.0, "start() resets the elapsed time");
    pin_time(None);
}
