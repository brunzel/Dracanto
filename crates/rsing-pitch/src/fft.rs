//! Reusable radix-two transform for the detector and echo estimator.
use std::f64::consts::TAU;
#[derive(Clone, Copy, Default)]
pub(crate) struct Complex {
    pub re: f64,
    pub im: f64,
}

pub(crate) struct Plan {
    roots: Vec<Complex>,
    rev: Vec<usize>,
}
impl Plan {
    pub fn new(size: usize) -> Self {
        assert!(size.is_power_of_two());
        Self {
            roots: (0..size / 2)
                .map(|i| {
                    let (im, re) = (-TAU * i as f64 / size as f64).sin_cos();
                    Complex { re, im }
                })
                .collect(),
            rev: (0..size)
                .map(|i| i.reverse_bits() >> (usize::BITS - size.ilog2()))
                .collect(),
        }
    }
    pub fn run(&self, x: &mut [Complex]) {
        let size = x.len();
        debug_assert_eq!(size, self.rev.len());
        for (i, &j) in self.rev.iter().enumerate() {
            if i < j {
                x.swap(i, j);
            }
        }
        let mut half = 1;
        while half < size {
            let stride = size / (2 * half);
            for chunk in x.chunks_exact_mut(half * 2) {
                let (a, b) = chunk.split_at_mut(half);
                for i in 0..half {
                    let t = self.roots[i * stride];
                    let re = b[i].re * t.re - b[i].im * t.im;
                    let im = b[i].re * t.im + b[i].im * t.re;
                    b[i] = Complex {
                        re: a[i].re - re,
                        im: a[i].im - im,
                    };
                    a[i].re += re;
                    a[i].im += im;
                }
            }
            half *= 2;
        }
    }
}
