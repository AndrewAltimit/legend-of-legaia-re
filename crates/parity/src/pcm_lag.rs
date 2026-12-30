//! The lag searches of the PCM scorers, done once per sample instead of once
//! per lag.
//!
//! Each search ([`crate::pcm_retail`]) asks which shift of one signal fits
//! another best, trying every sample of a reach that runs to thousands. Summed
//! lag by lag that is most of what a scored cast costs. The dot products of
//! every lag come out of one FFT, a hair off the summed ones, so the FFT only
//! names the lags that can still win ([`contenders`]) and the caller sums those
//! the way it always did. The winner, and every figure read off it, is the bit
//! pattern the full search gives.

/// Relative error allowed on an FFT dot product, against the product of the two
/// signals' norms. The transform's own is a few units of `f64`'s last place
/// times the log of its length, about `1e-14` at the longest used here.
const TOLERANCE: f64 = 1e-11;

/// In-place radix-2 FFT of `(re, im)`, a power of two long. `inverse` leaves
/// out the `1 / n`.
fn fft(re: &mut [f64], im: &mut [f64], twiddle: &[(f64, f64)], inverse: bool) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        let stride = n / (2 * half);
        for start in (0..n).step_by(2 * half) {
            let (ra, rb) = re[start..start + 2 * half].split_at_mut(half);
            let (ia, ib) = im[start..start + 2 * half].split_at_mut(half);
            for k in 0..half {
                let (c, s) = twiddle[k * stride];
                let s = if inverse { -s } else { s };
                let (tr, ti) = (rb[k] * c - ib[k] * s, rb[k] * s + ib[k] * c);
                (rb[k], ib[k]) = (ra[k] - tr, ia[k] - ti);
                ra[k] += tr;
                ia[k] += ti;
            }
        }
        half *= 2;
    }
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// The part of `b` that `a` meets at the lags `lo..=hi`.
fn reached<'a>(a: &[f64], b: &'a [f64], lo: i64, hi: i64) -> &'a [f64] {
    let from = lo.clamp(0, b.len() as i64);
    let to = (hi + a.len() as i64).clamp(from, b.len() as i64);
    &b[from as usize..to as usize]
}

/// `sum(a[t] * b[t + lag])` for every `lag` in `lo..=hi`, `b` reading zero
/// outside its samples, each within [`TOLERANCE`] of the summed value.
///
/// `a` goes through a block at a time: a transform the size of the reach stays
/// in the cache where one the size of the recording does not.
fn cross_dots(a: &[f64], b: &[f64], lo: i64, hi: i64) -> Vec<f64> {
    let lags = (hi - lo + 1).max(0) as usize;
    let mut out = vec![0.0; lags];
    // One transform takes both signals, so its rounding on either is the
    // louder one's: they go in at one loudness, and silence is not put through.
    let (na, nb) = (norm(a), norm(reached(a, b, lo, hi)));
    if lags == 0 || na == 0.0 || nb == 0.0 {
        return out;
    }
    let n = (4 * lags).min(a.len() + lags).next_power_of_two().max(2);
    let block = n - lags + 1;
    let twiddle: Vec<(f64, f64)> = (0..n / 2)
        .map(|k| {
            let w = -std::f64::consts::TAU * k as f64 / n as f64;
            (w.cos(), w.sin())
        })
        .collect();
    let (mut re, mut im) = (vec![0.0; n], vec![0.0; n]);
    let (mut pr, mut pi) = (vec![0.0; n], vec![0.0; n]);
    for (i, part) in a.chunks(block).enumerate() {
        // Both signals are real, so one transform takes the two: `x = b + i a`.
        let from = (i * block) as i64 + lo;
        for (t, v) in re.iter_mut().enumerate() {
            let at = usize::try_from(from + t as i64).ok();
            *v = at.and_then(|k| b.get(k)).map_or(0.0, |x| x / nb);
        }
        im.fill(0.0);
        im.iter_mut().zip(part).for_each(|(v, x)| *v = x / na);
        fft(&mut re, &mut im, &twiddle, false);
        // B = (X(k) + conj X(-k)) / 2, A = (X(k) - conj X(-k)) / 2i; B * conj A.
        for k in 0..n {
            let m = (n - k) % n;
            let (br, bi) = ((re[k] + re[m]) * 0.5, (im[k] - im[m]) * 0.5);
            let (ar, ai) = ((im[k] + im[m]) * 0.5, (re[m] - re[k]) * 0.5);
            pr[k] = br * ar + bi * ai;
            pi[k] = bi * ar - br * ai;
        }
        fft(&mut pr, &mut pi, &twiddle, true);
        for (o, v) in out.iter_mut().zip(&pr) {
            *o += v / n as f64 * (na * nb);
        }
    }
    out
}

/// The lags of `lo..=hi`, `step` apart, that can hold the highest
/// `dot(lag) / scale(lag)` with `dot(lag) = sum(a[t] * b[t + lag])`, in order.
/// A lag `scale` has no answer for is not a candidate, as the caller's own
/// search would pass it over. Every lag that ties with the highest is in, so a
/// search over these alone, summed exactly, ends on the lag the full one does.
pub fn contenders(
    a: &[f64],
    b: &[f64],
    (lo, hi): (i64, i64),
    step: usize,
    scale: impl Fn(i64) -> Option<f64>,
) -> Vec<i64> {
    let dots = cross_dots(a, b, lo, hi);
    let slack = TOLERANCE * norm(a) * norm(reached(a, b, lo, hi));
    let bounds: Vec<(i64, f64, f64)> = (lo..=hi)
        .zip(&dots)
        .step_by(step)
        .filter_map(|(lag, dot)| {
            let n = scale(lag)?;
            Some((lag, (dot - slack) / n, (dot + slack) / n))
        })
        .collect();
    let floor = bounds.iter().map(|b| b.1).fold(f64::MIN, f64::max);
    // A hair under the floor, for the divisions' own rounding.
    let floor = floor - floor.abs() * TOLERANCE;
    bounds
        .into_iter()
        .filter(|&(_, _, most)| most >= floor)
        .map(|(lag, ..)| lag)
        .collect()
}

/// `sum(v * v)` over any stretch of a signal. The scorers' signals of the
/// engine's mix are half integers, whose squares sum without rounding, so a
/// difference of running sums is the figure a loop over the stretch gives.
pub struct Energy(Vec<f64>);

impl Energy {
    pub fn new(v: &[f64]) -> Self {
        let mut sum = 0.0;
        let mut out = Vec::with_capacity(v.len() + 1);
        out.push(0.0);
        out.extend(v.iter().map(|x| {
            sum += x * x;
            sum
        }));
        Self(out)
    }

    /// Over `from..to`, what lies outside the signal reading zero.
    pub fn over(&self, from: i64, to: i64) -> f64 {
        let at = |i: i64| self.0[i.clamp(0, self.0.len() as i64 - 1) as usize];
        if to <= from { 0.0 } else { at(to) - at(from) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half integers, as the mono sum of two `i16` channels is.
    fn noise(n: usize, seed: u32) -> Vec<f64> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                f64::from((x >> 16) as i16) * 0.5
            })
            .collect()
    }

    fn summed(a: &[f64], b: &[f64], lag: i64) -> f64 {
        a.iter()
            .enumerate()
            .filter_map(|(t, x)| {
                let k = usize::try_from(t as i64 + lag).ok()?;
                Some(x * b.get(k)?)
            })
            .sum()
    }

    #[test]
    fn the_transform_gives_every_lags_dot_product() {
        let (a, b) = (noise(700, 1), noise(900, 2));
        let got = cross_dots(&a, &b, -300, 1000);
        let scale: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt()
            * b.iter().map(|x| x * x).sum::<f64>().sqrt();
        for (lag, got) in (-300..=1000).zip(got) {
            assert!(
                (got - summed(&a, &b, lag)).abs() < TOLERANCE * 0.1 * scale,
                "lag {lag}"
            );
        }
    }

    #[test]
    fn the_contenders_hold_the_full_searchs_winner_and_its_ties() {
        // Period 50: the peak repeats, and every repeat is a tie to keep.
        let cell = noise(50, 3);
        let b: Vec<f64> = cell.iter().copied().cycle().take(2000).collect();
        let a = b[..500].to_vec();
        let e = Energy::new(&b);
        let norm = |l: i64| Some(e.over(l, l + 500).max(1.0).sqrt());
        let got = contenders(&a, &b, (0, 1000), 1, norm);
        assert_eq!(got, (0..=1000).step_by(50).collect::<Vec<_>>());
        // On the caller's grid only.
        let got = contenders(&a, &b, (1, 1000), 2, norm);
        assert!(got.iter().all(|l| l % 2 == 1), "{got:?}");
        // A lag the caller would skip is skipped.
        let got = contenders(
            &a,
            &b,
            (0, 1000),
            1,
            |l| if l < 60 { None } else { norm(l) },
        );
        assert_eq!(got.first(), Some(&100));
        // A signal a millionth as loud as the other names the same lags.
        let faint: Vec<f64> = b.iter().map(|x| x * 1e-6).collect();
        let quiet = Energy::new(&faint);
        let got = contenders(&a, &faint, (0, 1000), 1, |l| {
            Some(quiet.over(l, l + 500).sqrt())
        });
        assert!((0..=1000).step_by(50).all(|l| got.contains(&l)), "{got:?}");
        // Silence: every lag ties.
        assert_eq!(
            contenders(&a, &[0.0; 900], (0, 9), 1, |_| Some(1.0)).len(),
            10
        );
    }

    #[test]
    fn a_running_energy_is_the_summed_one() {
        let v = noise(3000, 9);
        let e = Energy::new(&v);
        for (from, to) in [
            (0, 3000),
            (17, 2900),
            (-40, 12),
            (2990, 4000),
            (5, 5),
            (9, 3),
        ] {
            let sum: f64 = (from..to)
                .filter_map(|k| v.get(usize::try_from(k).ok()?))
                .map(|x| x * x)
                .sum();
            assert_eq!(e.over(from, to), sum, "{from}..{to}");
        }
    }
}
