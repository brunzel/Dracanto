//! Linear-interpolation resampler + channel adapter for the output callback
//! (only used when the device rejects the source format).

/// The sample of `frame` that device channel `channel` plays. Mono goes to the
/// two front speakers, a mono device plays the mix, and speakers beyond the
/// source channels stay silent: a voice from the subwoofer helps nobody.
fn adapt(frame: &[f32], channel: usize, dev_ch: usize) -> f32 {
    if dev_ch == 1 {
        frame.iter().sum::<f32>() / frame.len() as f32
    } else if frame.len() == 1 && channel < 2 {
        frame[0]
    } else {
        frame.get(channel).copied().unwrap_or(0.0)
    }
}

/// Resample `src` (interleaved, `src_rate`, `src_ch`) into `out`
/// (interleaved, `dev_rate`, `dev_ch`) with linear interpolation.
///
/// `pos` is the fractional source-frame position carried across calls.
/// Returns the number of whole source frames consumed; unconsumed tail
/// frames (beyond `pos.floor()`) are the caller's leftover for the next
/// block. Missing input zero-fills the rest of `out`. The final source frame
/// is held until its duration is exhausted; streaming callers must supply
/// interpolation lookahead except at EOF.
pub fn resample_into(
    src: &[f32],
    src_rate: u32,
    src_ch: usize,
    out: &mut [f32],
    dev_rate: u32,
    dev_ch: usize,
    pos: &mut f64,
) -> usize {
    let src_ch = src_ch.max(1);
    let dev_ch = dev_ch.max(1);
    let src_frames = src.len() / src_ch;
    let out_frames = out.len() / dev_ch;
    let step = src_rate as f64 / dev_rate.max(1) as f64;
    out.fill(0.0);

    for o in 0..out_frames {
        let p = *pos;
        let i0 = p.floor() as usize;
        if i0 >= src_frames {
            break;
        }
        let t = (p - i0 as f64) as f32;
        let i1 = (i0 + 1).min(src_frames - 1);
        let (first, second) = (&src[i0 * src_ch..][..src_ch], &src[i1 * src_ch..][..src_ch]);
        for c in 0..dev_ch {
            let a = adapt(first, c, dev_ch);
            let b = adapt(second, c, dev_ch);
            out[o * dev_ch + c] = a + (b - a) * t;
        }
        *pos += step;
    }
    let consumed = (*pos).floor().min(src_frames as f64) as usize;
    *pos -= consumed as f64;
    consumed
}
