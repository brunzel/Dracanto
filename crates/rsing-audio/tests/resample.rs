//! Tests for the output-callback resampler/channel adapter.

use rsing_audio::resample::resample_into;

#[test]
fn passthrough_same_rate_and_channels() {
    let src: Vec<f32> = (0..10).map(|i| i as f32).collect();
    let mut pos = 0.0;
    let mut out = vec![0.0f32; 6];
    let consumed = resample_into(&src, 1000, 1, &mut out, 1000, 1, &mut pos);
    assert_eq!(consumed, 6);
    assert_eq!(out, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(pos, 0.0);
}

#[test]
fn upsample_interpolates() {
    // 1000 Hz -> 2000 Hz: each output step advances the source by 0.5.
    let src = vec![0.0, 1.0];
    let mut pos = 0.0;
    let mut out = vec![0.0f32; 4];
    let consumed = resample_into(&src, 1000, 1, &mut out, 2000, 1, &mut pos);
    assert!((out[0] - 0.0).abs() < 1e-6);
    assert!((out[1] - 0.5).abs() < 1e-6);
    assert!((out[2] - 1.0).abs() < 1e-6);
    assert_eq!(out[3], 1.0);
    assert_eq!(consumed, 2);
    assert_eq!(pos, 0.0);
}

#[test]
fn downsample_uses_more_source() {
    // 2000 Hz -> 1000 Hz: each output step advances the source by 2.
    let src: Vec<f32> = (0..10).map(|i| i as f32).collect();
    let mut pos = 0.0;
    let mut out = vec![0.0f32; 4];
    let consumed = resample_into(&src, 2000, 1, &mut out, 1000, 1, &mut pos);
    assert_eq!(out, [0.0, 2.0, 4.0, 6.0]);
    assert_eq!(consumed, 8);
}

#[test]
fn channel_adaptation() {
    // Mono source, stereo output: both channels get the mono value.
    let src = vec![0.5, 0.25];
    let mut pos = 0.0;
    let mut out = vec![0.0f32; 4]; // 2 stereo frames
    let _ = resample_into(&src, 1000, 1, &mut out, 1000, 2, &mut pos);
    assert_eq!(out, [0.5, 0.5, 0.25, 0.25]);

    // A mono device plays both sides, not only the left one.
    let stereo = [1.0, 0.0, 0.5, 0.25];
    let (mut pos, mut out) = (0.0, [0.0f32; 2]);
    let _ = resample_into(&stereo, 1000, 2, &mut out, 1000, 1, &mut pos);
    assert_eq!(out, [0.5, 0.375]);

    // On surround devices only the front speakers play.
    for (source, channels, front) in [(&stereo[..], 2, [1.0, 0.0]), (&[0.5, 0.5][..], 1, [0.5; 2])]
    {
        let (mut pos, mut out) = (0.0, [9.0f32; 6]);
        let _ = resample_into(source, 1000, channels, &mut out, 1000, 6, &mut pos);
        assert_eq!(out[..2], front);
        assert_eq!(out[2..], [0.0; 4]);
    }
}

#[test]
fn short_input_zero_fills() {
    let src = vec![0.5];
    let mut pos = 0.0;
    let mut out = vec![1.0f32; 4];
    let consumed = resample_into(&src, 1000, 1, &mut out, 1000, 1, &mut pos);
    assert_eq!(consumed, 1);
    assert_eq!(out[0], 0.5);
    assert!(out[1..].iter().all(|v| *v == 0.0));
}

#[test]
fn exhausted_input_clears_entire_output() {
    for (src, initial_pos) in [(vec![], 0.0), (vec![0.5], 1.0)] {
        let mut pos = initial_pos;
        let mut out = [f32::NAN; 8];
        let consumed = resample_into(&src, 44100, 1, &mut out, 48000, 2, &mut pos);
        assert_eq!(out, [0.0; 8]);
        assert_eq!(consumed, src.len());
        assert_eq!(pos, 0.0);
    }
}
