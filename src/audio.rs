// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// This file is part of KaltVox.
//
// KaltVox is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// KaltVox is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with KaltVox. If not, see <https://www.gnu.org/licenses/>.

//! Playback through rodio, with a lock-free PCM ring buffer and real-FFT spectrum analyzer.

use std::f32::consts::TAU;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::source::{SeekError, Source};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Sample};

pub const BANDS: usize = 32;
pub const FREQ_MIN: f32 = 32.0;
pub const FREQ_MAX: f32 = 16000.0;

const FFT_SIZE: usize = 4096;
const HALF: usize = FFT_SIZE / 2;
const RING_LEN: usize = 8192;
const RING_MASK: usize = RING_LEN - 1;

pub fn band_center_hz(band: usize) -> f32 {
    let t = (band.min(BANDS - 1) as f32) / (BANDS - 1) as f32;
    FREQ_MIN * (FREQ_MAX / FREQ_MIN).powf(t)
}

pub struct Engine {
    _output: Option<MixerDeviceSink>,
    player: Option<Player>,
    viz: Arc<Viz>,
    pub error: Option<String>,
}

pub struct Viz {
    ring: Box<[AtomicU32]>,
    write_pos: AtomicUsize,
    sample_rate: AtomicU32,
    reset_gen: AtomicU64,
    analyzer: Mutex<SpectrumAnalyzer>,
}

impl Default for Viz {
    fn default() -> Self {
        Self::new()
    }
}

impl Viz {
    pub fn new() -> Self {
        let ring = (0..RING_LEN).map(|_| AtomicU32::new(0)).collect::<Vec<_>>().into_boxed_slice();
        Self {
            ring,
            write_pos: AtomicUsize::new(0),
            sample_rate: AtomicU32::new(44100),
            reset_gen: AtomicU64::new(0),
            analyzer: Mutex::new(SpectrumAnalyzer::new()),
        }
    }

    pub fn push_sample(&self, mono: f32) {
        let clean = if mono.is_finite() {
            mono
        } else {
            0.0
        };
        let pos = self.write_pos.load(Ordering::Relaxed);
        self.ring[pos & RING_MASK].store(clean.to_bits(), Ordering::Relaxed);
        self.write_pos.store(pos.wrapping_add(1), Ordering::Release);
    }

    pub fn reset(&self, sample_rate: u32) {
        self.sample_rate.store(sample_rate.max(8000), Ordering::Relaxed);
        for slot in self.ring.iter() {
            slot.store(0, Ordering::Relaxed);
        }
        self.write_pos.store(0, Ordering::Release);
        self.reset_gen.fetch_add(1, Ordering::Release);
    }

    pub fn clear(&self) {
        for slot in self.ring.iter() {
            slot.store(0, Ordering::Relaxed);
        }
        self.reset_gen.fetch_add(1, Ordering::Release);
    }

    pub fn levels(&self) -> [f32; BANDS] {
        let wp = self.write_pos.load(Ordering::Acquire);
        let sr = self.sample_rate.load(Ordering::Relaxed).max(8000);
        let gen = self.reset_gen.load(Ordering::Acquire);
        let mut analyzer = self.analyzer.lock().unwrap_or_else(|e| e.into_inner());
        if analyzer.last_wp == wp && analyzer.last_gen == gen && analyzer.last_sr == sr {
            return analyzer.last_levels;
        }
        let start = wp.wrapping_sub(FFT_SIZE);
        for i in 0..FFT_SIZE {
            let bits = self.ring[start.wrapping_add(i) & RING_MASK].load(Ordering::Relaxed);
            analyzer.samples[i] = f32::from_bits(bits);
        }
        analyzer.compute_magnitudes();
        let levels = analyzer.bands_from_mags(sr);
        analyzer.last_wp = wp;
        analyzer.last_gen = gen;
        analyzer.last_sr = sr;
        analyzer.last_levels = levels;
        levels
    }
}

struct SpectrumAnalyzer {
    hann: Box<[f32]>,
    bit_rev: Box<[usize]>,
    unpack_cos: Box<[f32]>,
    unpack_sin: Box<[f32]>,
    samples: Box<[f32]>,
    re: Box<[f32]>,
    im: Box<[f32]>,
    mags: Box<[f32]>,
    last_wp: usize,
    last_gen: u64,
    last_sr: u32,
    last_levels: [f32; BANDS],
}

impl SpectrumAnalyzer {
    fn new() -> Self {
        let hann = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (TAU * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let bits = HALF.trailing_zeros();
        let bit_rev = (0..HALF)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let unpack_cos = (0..HALF)
            .map(|k| (TAU * k as f32 / FFT_SIZE as f32).cos())
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let unpack_sin = (0..HALF)
            .map(|k| -(TAU * k as f32 / FFT_SIZE as f32).sin())
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self {
            hann,
            bit_rev,
            unpack_cos,
            unpack_sin,
            samples: vec![0.0; FFT_SIZE].into_boxed_slice(),
            re: vec![0.0; HALF].into_boxed_slice(),
            im: vec![0.0; HALF].into_boxed_slice(),
            mags: vec![0.0; HALF + 1].into_boxed_slice(),
            last_wp: usize::MAX,
            last_gen: u64::MAX,
            last_sr: 0,
            last_levels: [0.0; BANDS],
        }
    }

    fn compute_magnitudes(&mut self) {
        for k in 0..HALF {
            let even = 2 * k;
            let odd = even + 1;
            self.re[k] = self.samples[even] * self.hann[even];
            self.im[k] = self.samples[odd] * self.hann[odd];
        }

        // Bit-reversal permutation.
        for i in 0..HALF {
            let j = self.bit_rev[i];
            if i < j {
                self.re.swap(i, j);
                self.im.swap(i, j);
            }
        }

        // In-place iterative radix-2 Cooley-Tukey FFT on HALF complex samples.
        let mut len = 2usize;
        while len <= HALF {
            let half = len / 2;
            let angle = -TAU / len as f32;
            let (wlen_sin, wlen_cos) = angle.sin_cos();
            let mut start = 0usize;
            while start < HALF {
                let mut w_re = 1.0f32;
                let mut w_im = 0.0f32;
                for j in 0..half {
                    let u = start + j;
                    let v = u + half;
                    let t_re = w_re * self.re[v] - w_im * self.im[v];
                    let t_im = w_re * self.im[v] + w_im * self.re[v];
                    let u_re = self.re[u];
                    let u_im = self.im[u];
                    self.re[u] = u_re + t_re;
                    self.im[u] = u_im + t_im;
                    self.re[v] = u_re - t_re;
                    self.im[v] = u_im - t_im;
                    let next_re = w_re * wlen_cos - w_im * wlen_sin;
                    w_im = w_re * wlen_sin + w_im * wlen_cos;
                    w_re = next_re;
                }
                start += len;
            }
            len <<= 1;
        }

        // Unpack HALF-point complex FFT into real FFT magnitudes [0..=HALF].
        let norm_dc = FFT_SIZE as f32 * 0.5;
        let norm = FFT_SIZE as f32 * 0.25;
        self.mags[0] = (self.re[0] + self.im[0]).abs() / norm_dc;
        self.mags[HALF] = (self.re[0] - self.im[0]).abs() / norm_dc;
        for k in 1..HALF {
            let mk = HALF - k;
            let e_re = 0.5 * (self.re[k] + self.re[mk]);
            let e_im = 0.5 * (self.im[k] - self.im[mk]);
            let o_re = 0.5 * (self.im[k] + self.im[mk]);
            let o_im = -0.5 * (self.re[k] - self.re[mk]);
            let c = self.unpack_cos[k];
            let s = self.unpack_sin[k];
            let x_re = e_re + c * o_re - s * o_im;
            let x_im = e_im + c * o_im + s * o_re;
            self.mags[k] = (x_re * x_re + x_im * x_im).sqrt() / norm;
        }
    }

    fn bands_from_mags(&self, sample_rate: u32) -> [f32; BANDS] {
        let df = sample_rate as f32 / FFT_SIZE as f32;
        let half_step = (FREQ_MAX / FREQ_MIN).powf(0.5 / (BANDS - 1) as f32);
        let mut out = [0.0f32; BANDS];
        for (band, slot) in out.iter_mut().enumerate() {
            let fc = band_center_hz(band);
            let f_lo = fc / half_step;
            let f_hi = fc * half_step;
            let b_lo = (f_lo / df).max(1.0);
            let b_hi = (f_hi / df).min(HALF as f32);
            let i_lo = b_lo.ceil() as usize;
            let i_hi = b_hi.floor() as usize;
            let mag = if i_hi >= i_lo && i_hi <= HALF {
                let mut peak = 0.0f32;
                let mut sum_sq = 0.0f32;
                let count = (i_hi - i_lo + 1) as f32;
                for i in i_lo..=i_hi {
                    let m = self.mags[i];
                    if m > peak {
                        peak = m;
                    }
                    sum_sq += m * m;
                }
                let rms = (sum_sq / count).sqrt();
                0.65 * peak + 0.35 * rms
            } else {
                let bc = (fc / df).clamp(1.0, HALF as f32);
                let idx = (bc.floor() as usize).min(HALF - 1);
                let frac = bc - idx as f32;
                self.mags[idx] * (1.0 - frac) + self.mags[idx + 1] * frac
            };
            let db = 20.0 * mag.max(1e-7).log10();
            let tilt_db = 2.2 * (fc / 250.0).log2();
            let norm = ((db + tilt_db + 58.0) / 54.0).clamp(0.0, 1.0);
            *slot = norm.powf(1.15);
        }
        out
    }
}

impl Engine {
    pub fn open() -> Self {
        let viz = Arc::new(Viz::new());
        match DeviceSinkBuilder::open_default_sink() {
            Ok(output) => {
                let player = Player::connect_new(&output.mixer());
                Self {
                    _output: Some(output),
                    player: Some(player),
                    viz,
                    error: None,
                }
            }
            Err(e) => Self {
                _output: None,
                player: None,
                viz,
                error: Some(format!("No audio device: {e}")),
            },
        }
    }

    pub fn viz(&self) -> Arc<Viz> {
        self.viz.clone()
    }

    pub fn play_file(&mut self, path: &Path) -> Result<(), String> {
        let player = self
            .player
            .as_ref()
            .ok_or_else(|| self.error.clone().unwrap_or_else(|| "Audio is unavailable".into()))?;
        let file = File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        let decoder = Decoder::try_from(BufReader::new(file))
            .map_err(|e| format!("cannot decode {}: {e}", path.display()))?;
        let channels = decoder.channels().get().max(1);
        let sample_rate = decoder.sample_rate().get();
        self.viz.reset(sample_rate);
        let source = LevelTap {
            inner: decoder,
            viz: self.viz.clone(),
            channels,
            frame_sum: 0.0,
            frame_ch: 0,
        };
        player.clear();
        player.append(source);
        player.play();
        Ok(())
    }

    pub fn set_volume(&self, volume: f32) {
        if let Some(player) = &self.player {
            player.set_volume(volume.clamp(0.0, 1.0));
        }
    }

    pub fn pause(&self) {
        if let Some(player) = &self.player {
            player.pause();
        }
    }

    pub fn resume(&self) {
        if let Some(player) = &self.player {
            player.play();
        }
    }

    pub fn is_paused(&self) -> bool {
        self.player.as_ref().is_some_and(|p| p.is_paused())
    }

    pub fn position(&self) -> Duration {
        self.player.as_ref().map(|p| p.get_pos()).unwrap_or(Duration::ZERO)
    }

    pub fn seek(&self, pos: Duration) {
        if let Some(player) = &self.player {
            let _ = player.try_seek(pos);
        }
    }

    pub fn empty(&self) -> bool {
        self.player.as_ref().is_none_or(|p| p.empty())
    }

    pub fn stop(&self) {
        if let Some(player) = &self.player {
            player.stop();
        }
        self.viz.clear();
    }
}

struct LevelTap<I> {
    inner: I,
    viz: Arc<Viz>,
    channels: u16,
    frame_sum: f32,
    frame_ch: u16,
}

impl<I> Iterator for LevelTap<I>
where
    I: Iterator<Item = Sample>,
{
    type Item = Sample;

    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        self.frame_sum += sample;
        self.frame_ch += 1;
        if self.frame_ch >= self.channels {
            let mono = self.frame_sum / self.channels as f32;
            self.viz.push_sample(mono);
            self.frame_sum = 0.0;
            self.frame_ch = 0;
        }
        Some(sample)
    }
}

impl<I> Source for LevelTap<I>
where
    I: Source<Item = Sample>,
{
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> rodio::SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.frame_sum = 0.0;
        self.frame_ch = 0;
        self.viz.clear();
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nearest_band(freq: f32) -> usize {
        (0..BANDS)
            .min_by(|&a, &b| {
                let da = (band_center_hz(a).ln() - freq.ln()).abs();
                let db = (band_center_hz(b).ln() - freq.ln()).abs();
                da.partial_cmp(&db).unwrap()
            })
            .unwrap()
    }

    #[test]
    fn band_frequencies_are_monotonic_and_span_range() {
        assert!((band_center_hz(0) - FREQ_MIN).abs() < 0.01);
        assert!((band_center_hz(BANDS - 1) - FREQ_MAX).abs() < 0.5);
        for i in 1..BANDS {
            assert!(band_center_hz(i) > band_center_hz(i - 1));
        }
    }

    #[test]
    fn fft_detects_sine_wave_frequencies() {
        let sr = 44100u32;
        let viz = Viz::new();
        for freq in [63.0f32, 440.0, 1000.0, 4000.0, 12000.0] {
            viz.reset(sr);
            for n in 0..FFT_SIZE {
                let s = 0.6 * (TAU * freq * n as f32 / sr as f32).sin();
                viz.push_sample(s);
            }
            let levels = viz.levels();
            let (peak_band, &peak_val) =
                levels.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()).unwrap();
            let expected = nearest_band(freq);
            assert!(
                peak_band.abs_diff(expected) <= 1,
                "freq={freq}Hz: expected band {expected} ({:.1}Hz), got {peak_band} ({:.1}Hz)",
                band_center_hz(expected),
                band_center_hz(peak_band)
            );
            assert!(peak_val > 0.5, "freq={freq}Hz: weak peak {peak_val}");
            for (b, &v) in levels.iter().enumerate() {
                if b.abs_diff(expected) >= 4 {
                    assert!(
                        v < 0.15,
                        "freq={freq}Hz: spectral leakage at band {b} ({:.1}Hz) = {v}",
                        band_center_hz(b)
                    );
                }
            }
        }
    }

    #[test]
    fn clear_zeros_spectrum() {
        let viz = Viz::new();
        viz.reset(44100);
        for n in 0..FFT_SIZE {
            viz.push_sample(0.5 * (TAU * 440.0 * n as f32 / 44100.0).sin());
        }
        assert!(viz.levels().iter().any(|&v| v > 0.5));
        viz.clear();
        assert_eq!(viz.levels(), [0.0; BANDS]);
    }
}
