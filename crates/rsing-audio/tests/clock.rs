//! Tests for the public interface of the song clock.

use rsing_audio::SongClock;

#[test]
fn starts_at_zero() {
    assert_eq!(SongClock::new().position_ms(), 0.0);
}

#[test]
fn set_and_advance() {
    let c = SongClock::new();
    c.set_position_ms(123.5);
    assert_eq!(c.position_ms(), 123.5);
    c.advance_ms(10.0);
    assert_eq!(c.position_ms(), 133.5);
    c.advance_ms(-23.5);
    assert_eq!(c.position_ms(), 110.0);
}

#[test]
fn reset() {
    let c = SongClock::new();
    c.set_position_ms(999.0);
    c.reset();
    assert_eq!(c.position_ms(), 0.0);
}

#[test]
fn shared_across_threads() {
    // The clock is written by the realtime callback and read by the UI.
    let c = std::sync::Arc::new(SongClock::new());
    let h = std::thread::spawn({
        let c = std::sync::Arc::clone(&c);
        move || c.set_position_ms(42.0)
    });
    h.join().unwrap();
    assert_eq!(c.position_ms(), 42.0);
}
