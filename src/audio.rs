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

use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex};
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::cpal::{self, BufferSize};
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

#[derive(Clone, Copy)]
struct BandBin {
    i_lo: usize,
    i_hi: usize,
    interp_idx: usize,
    interp_frac: f32,
    tilt_db: f32,
}

impl BandBin {
    const ZERO: Self = Self {
        i_lo: 1,
        i_hi: 0,
        interp_idx: 0,
        interp_frac: 0.0,
        tilt_db: 0.0,
    };
}

struct SpectrumAnalyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    hann: Box<[f32]>,
    samples: Box<[f32]>,
    input: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    mags: Box<[f32]>,
    band_bins: [BandBin; BANDS],
    cached_sr: u32,
    last_wp: usize,
    last_gen: u64,
    last_sr: u32,
    last_levels: [f32; BANDS],
}

impl SpectrumAnalyzer {
    fn new() -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let input = fft.make_input_vec();
        let spectrum = fft.make_output_vec();
        let scratch = fft.make_scratch_vec();
        let hann = (0..FFT_SIZE)
            .map(|i| 0.5 * (1.0 - (TAU * i as f32 / (FFT_SIZE - 1) as f32).cos()))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self {
            fft,
            hann,
            samples: vec![0.0; FFT_SIZE].into_boxed_slice(),
            input,
            spectrum,
            scratch,
            mags: vec![0.0; HALF + 1].into_boxed_slice(),
            band_bins: [BandBin::ZERO; BANDS],
            cached_sr: 0,
            last_wp: usize::MAX,
            last_gen: u64::MAX,
            last_sr: 0,
            last_levels: [0.0; BANDS],
        }
    }

    fn ensure_band_bins(&mut self, sample_rate: u32) {
        if self.cached_sr == sample_rate {
            return;
        }
        let df = sample_rate as f32 / FFT_SIZE as f32;
        let half_step = (FREQ_MAX / FREQ_MIN).powf(0.5 / (BANDS - 1) as f32);
        for (band, slot) in self.band_bins.iter_mut().enumerate() {
            let fc = band_center_hz(band);
            let f_lo = fc / half_step;
            let f_hi = fc * half_step;
            let b_lo = (f_lo / df).max(1.0);
            let b_hi = (f_hi / df).min(HALF as f32);
            let bc = (fc / df).clamp(1.0, HALF as f32);
            let interp_idx = (bc.floor() as usize).min(HALF - 1);
            *slot = BandBin {
                i_lo: b_lo.ceil() as usize,
                i_hi: b_hi.floor() as usize,
                interp_idx,
                interp_frac: bc - interp_idx as f32,
                tilt_db: 2.2 * (fc / 250.0).log2(),
            };
        }
        self.cached_sr = sample_rate;
    }

    fn compute_magnitudes(&mut self) {
        for i in 0..FFT_SIZE {
            self.input[i] = self.samples[i] * self.hann[i];
        }
        let _ =
            self.fft.process_with_scratch(&mut self.input, &mut self.spectrum, &mut self.scratch);
        let norm_dc = FFT_SIZE as f32 * 0.5;
        let norm = FFT_SIZE as f32 * 0.25;
        self.mags[0] = self.spectrum[0].re.abs() / norm_dc;
        self.mags[HALF] = self.spectrum[HALF].re.abs() / norm_dc;
        for k in 1..HALF {
            let c = self.spectrum[k];
            self.mags[k] = (c.re * c.re + c.im * c.im).sqrt() / norm;
        }
    }

    fn bands_from_mags(&mut self, sample_rate: u32) -> [f32; BANDS] {
        self.ensure_band_bins(sample_rate);
        let mut out = [0.0f32; BANDS];
        for (band, slot) in out.iter_mut().enumerate() {
            let cfg = self.band_bins[band];
            let mag = if cfg.i_hi >= cfg.i_lo && cfg.i_hi <= HALF {
                let mut peak = 0.0f32;
                let mut sum_sq = 0.0f32;
                let count = (cfg.i_hi - cfg.i_lo + 1) as f32;
                for i in cfg.i_lo..=cfg.i_hi {
                    let m = self.mags[i];
                    if m > peak {
                        peak = m;
                    }
                    sum_sq += m * m;
                }
                let rms = (sum_sq / count).sqrt();
                0.65 * peak + 0.35 * rms
            } else {
                let idx = cfg.interp_idx;
                self.mags[idx] * (1.0 - cfg.interp_frac) + self.mags[idx + 1] * cfg.interp_frac
            };
            let db = 20.0 * mag.max(1e-7).log10();
            let norm = ((db + cfg.tilt_db + 58.0) / 54.0).clamp(0.0, 1.0);
            *slot = norm.powf(1.15);
        }
        out
    }
}

impl Engine {
    pub fn uninitialized(viz: Arc<Viz>) -> Self {
        Self {
            _output: None,
            player: None,
            viz,
            error: None,
        }
    }

    pub fn init_device(&mut self) {
        if self.player.is_some() || self.error.is_some() {
            return;
        }
        match open_shared_sink() {
            Ok(output) => {
                let player = Player::connect_new(&output.mixer());
                self._output = Some(output);
                self.player = Some(player);
            }
            Err(e) => {
                self.error = Some(format!("No audio device: {e}"));
            }
        }
    }

    pub fn open() -> Self {
        let mut engine = Self::uninitialized(Arc::new(Viz::new()));
        engine.init_device();
        engine
    }

    pub fn viz(&self) -> Arc<Viz> {
        self.viz.clone()
    }

    pub fn play_file(&mut self, path: &Path) -> Result<(), String> {
        self.init_device();
        let player = self
            .player
            .as_ref()
            .ok_or_else(|| self.error.clone().unwrap_or_else(|| "Audio is unavailable".into()))?;
        let file = File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
        let decoder = Decoder::try_from(BufReader::with_capacity(64 * 1024, file))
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

/// Opens a playback stream that shares the sound card with other applications.
///
/// rodio's `open_default_sink` uses the ALSA `default` PCM and, if that fails,
/// every other PCM including `hw:`. When `default` is not the PipeWire plugin it
/// opens the sound card directly. A USB interface without a mixer accepts only
/// one client, PipeWire then reports the device busy, and every other
/// application goes silent. Playback stays on the `pipewire` or `pulse` PCM.
fn open_shared_sink() -> Result<MixerDeviceSink, String> {
    let host = cpal::default_host();
    let enumerated = host.output_devices().map_err(|e| e.to_string())?;
    let mut candidates: Vec<(u8, String, cpal::Device)> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for device in host.default_output_device().into_iter().chain(enumerated) {
        let pcm_id = device_pcm_id(&device);
        if !seen.insert(pcm_id.clone()) || !pcm_is_shared(&pcm_id) {
            continue;
        }
        candidates.push((pcm_rank(&pcm_id), pcm_id, device));
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut last_err: Option<String> = None;
    for (_, pcm_id, device) in candidates {
        match open_device_sink(device) {
            Ok(sink) => return Ok(sink),
            Err(err) => last_err = Some(format!("{pcm_id}: {err}")),
        }
    }

    Err(last_err.unwrap_or_else(|| "No audio device".to_string()))
}

fn open_device_sink(device: cpal::Device) -> Result<MixerDeviceSink, String> {
    // A fixed period makes the PipeWire ALSA plugin reject the stream and sends
    // rodio on to the next PCM, which is the exclusive hardware device.
    DeviceSinkBuilder::from_device(device)
        .map_err(|e| e.to_string())?
        .with_buffer_size(BufferSize::Default)
        .open_sink_or_fallback()
        .map_err(|e| e.to_string())
}

fn device_pcm_id(device: &cpal::Device) -> String {
    device.description().ok().and_then(|desc| desc.driver().map(str::to_owned)).unwrap_or_default()
}

/// `true` when opening this PCM goes through a sound server instead of the card.
fn pcm_is_shared(pcm_id: &str) -> bool {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pcm_id;
        true
    }

    #[cfg(target_os = "linux")]
    {
        matches!(pcm_id.trim().to_ascii_lowercase().as_str(), "pipewire" | "pulse")
    }
}

fn pcm_rank(pcm_id: &str) -> u8 {
    match pcm_id.trim().to_ascii_lowercase().as_str() {
        "pipewire" => 0,
        "pulse" => 1,
        _ => 2,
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
    fn shared_pcm_rejects_direct_hardware_devices() {
        #[cfg(target_os = "linux")]
        {
            assert!(pcm_is_shared("pipewire"));
            assert!(pcm_is_shared("pulse"));
            assert!(!pcm_is_shared("default"));
            assert!(!pcm_is_shared("sysdefault"));
            assert!(!pcm_is_shared(""));
            assert!(!pcm_is_shared("null"));
            assert!(!pcm_is_shared("jack"));
            assert!(!pcm_is_shared("hw:0,0"));
            assert!(!pcm_is_shared("hw:CARD=U192k,DEV=0"));
            assert!(!pcm_is_shared("plughw:CARD=U192k,DEV=0"));
            assert_eq!(pcm_rank("pipewire"), 0);
            assert!(pcm_rank("pulse") > pcm_rank("pipewire"));
        }
        #[cfg(not(target_os = "linux"))]
        {
            assert!(pcm_is_shared("hw:0,0"));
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
