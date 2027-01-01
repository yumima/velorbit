//! Graphics calibration from rendered frames (R151, #353). The front end draws the same
//! offline scene at each preset; this policy excludes warm-up and chooses for smooth 60 fps.
//! Also whether a computer's graphics are too weak for the 3D world at all (R426).

use std::time::Duration;

use orqwa_storage::computer::MeasuredGraphics;

use crate::GraphicsQuality;

/// Seconds to compile shaders and settle each preset before measuring it.
const WARMUP: f64 = 3.0;
/// Seconds of rendered frames to measure per preset.
const SAMPLE: f64 = 3.0;
/// A little scheduling tolerance around the 60 fps budget, including 59.94 Hz displays.
const BUDGET: f64 = 1.05 / 60.0;

/// Slower than this at the lowest quality, the 3D world is too slow to ride with (R426): 30 fps.
/// Between that and 60 fps it is less smooth, but the rider's to choose.
const TOO_SLOW: f64 = 1.0 / 30.0;

/// Names of renderers that draw on the processor, for drivers that do not say so themselves.
const SOFTWARE: [&str; 4] = [
    "llvmpipe",
    "lavapipe",
    "swiftshader",
    "microsoft basic render",
];

/// Whether a computer's graphics can draw the 3D world (R426).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    /// Too weak: measured, or no graphics card at all.
    Weak,
    /// Nothing measured yet. A name alone does not tell (ADR 0034).
    Unknown,
    /// Measured fast enough.
    Enough,
}

impl Power {
    /// The name passed to the front end.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Weak => "weak",
            Self::Unknown => "unknown",
            Self::Enough => "enough",
        }
    }
}

/// The power of the graphics `adapter`, which draws on the processor if `software`, given what
/// was `measured` before; a measurement of another adapter says nothing about this one.
#[must_use]
pub fn power(adapter: &str, software: bool, measured: Option<&MeasuredGraphics>) -> Power {
    let name = adapter.to_lowercase();
    if software || SOFTWARE.iter().any(|known| name.contains(known)) {
        return Power::Weak;
    }
    match measured.filter(|measured| measured.adapter == adapter) {
        Some(measured) if measured.too_slow => Power::Weak,
        Some(_) => Power::Enough,
        None => Power::Unknown,
    }
}

/// Whether frames taking `seconds` at the lowest quality are too slow to ride with.
#[must_use]
pub fn too_slow(seconds: f64) -> bool {
    seconds > TOO_SLOW
}

/// The result of one preset's measured frames.
#[derive(Debug, Clone, Copy)]
pub struct Measurement {
    /// The preset that was drawn, with its details following Auto.
    pub quality: GraphicsQuality,
    /// 95th percentile frame time, excluding shader warm-up.
    pub p95: Duration,
    /// Mean rendered frames per second.
    pub fps: f64,
}

/// One cancellable run. No settings are written until the front end applies a complete run.
#[derive(Debug, Default)]
pub struct Benchmark {
    warmup: f64,
    elapsed: f64,
    frames: Vec<f64>,
    measurements: Vec<Measurement>,
}

impl Benchmark {
    /// The preset to draw next; `None` after all four have been measured.
    #[must_use]
    pub fn quality(&self) -> Option<GraphicsQuality> {
        GraphicsQuality::ALL.get(self.measurements.len()).copied()
    }

    /// Records wall time between completed frames, in seconds. Invalid durations are ignored.
    /// Returns true when the front end must switch presets (or the run has finished).
    pub fn frame(&mut self, seconds: f64) -> bool {
        let Some(quality) = self.quality() else {
            return false;
        };
        if !seconds.is_finite() || seconds <= 0.0 || seconds > 60.0 {
            return false;
        }
        if self.warmup < WARMUP {
            self.warmup += seconds;
            return false;
        }
        self.elapsed += seconds;
        self.frames.push(seconds);
        if self.elapsed < SAMPLE {
            return false;
        }
        self.frames.sort_by(f64::total_cmp);
        let index = (self.frames.len() * 95 / 100).min(self.frames.len() - 1);
        #[allow(clippy::cast_precision_loss)] // a few thousand frames at most
        let fps = self.frames.len() as f64 / self.frames.iter().sum::<f64>();
        self.measurements.push(Measurement {
            quality,
            p95: Duration::from_secs_f64(self.frames[index]),
            fps,
        });
        self.frames.clear();
        self.warmup = 0.0;
        self.elapsed = 0.0;
        true
    }

    /// Measurements so far, from Low to Ultra.
    #[must_use]
    pub fn measurements(&self) -> &[Measurement] {
        &self.measurements
    }

    /// Highest preset whose slow frames meet the budget, or Low if none do. An incomplete
    /// run has no recommendation, including when cancelled or no frames were rendered.
    #[must_use]
    pub fn recommendation(&self) -> Option<Measurement> {
        if self.quality().is_some() {
            return None;
        }
        self.measurements
            .iter()
            .rev()
            .find(|sample| sample.p95.as_secs_f64() <= BUDGET)
            .or_else(|| self.measurements.first())
            .copied()
    }

    /// Whether this measurement met the smooth 60 fps target.
    #[must_use]
    pub fn meets_target(measurement: Measurement) -> bool {
        measurement.p95.as_secs_f64() <= BUDGET
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(run: &mut Benchmark, seconds: f64) {
        // Slow shader compilation is deliberately excluded from the recommendation.
        assert!(!run.frame(WARMUP));
        while !run.frame(seconds) {}
    }

    #[test]
    fn graphics_are_weak_only_when_measured_slow_or_drawn_by_the_processor() {
        let slow = MeasuredGraphics {
            adapter: "Small GPU".to_owned(),
            too_slow: true,
        };
        let fast = MeasuredGraphics {
            too_slow: false,
            ..slow.clone()
        };
        assert_eq!(power("Small GPU", false, None), Power::Unknown);
        assert_eq!(power("Small GPU", false, Some(&slow)), Power::Weak);
        assert_eq!(power("Small GPU", false, Some(&fast)), Power::Enough);
        assert_eq!(
            power("New GPU", false, Some(&slow)),
            Power::Unknown,
            "another card was measured"
        );
        assert_eq!(power("Any", true, Some(&fast)), Power::Weak);
        assert_eq!(power("llvmpipe (LLVM 20)", false, None), Power::Weak);
        assert!(too_slow(0.05));
        assert!(!too_slow(0.02), "50 fps is the rider's to judge");
    }

    #[test]
    fn chooses_highest_preset_that_keeps_slow_frames_within_budget() {
        let mut run = Benchmark::default();
        for seconds in [0.008, 0.012, 0.016, 0.025] {
            measure(&mut run, seconds);
        }
        let chosen = run.recommendation().unwrap();
        assert_eq!(chosen.quality, GraphicsQuality::High);
        assert!(Benchmark::meets_target(chosen));
        assert_eq!(run.measurements().len(), 4);
    }

    #[test]
    fn low_is_the_fallback_and_ultra_is_available_on_fast_hardware() {
        for (seconds, expected, target) in [
            (0.05, GraphicsQuality::Low, false),
            (0.005, GraphicsQuality::Ultra, true),
        ] {
            let mut run = Benchmark::default();
            for _ in GraphicsQuality::ALL {
                measure(&mut run, seconds);
            }
            let chosen = run.recommendation().unwrap();
            assert_eq!(chosen.quality, expected);
            assert_eq!(Benchmark::meets_target(chosen), target);
            assert!(!run.frame(seconds), "completed runs ignore later frames");
        }
    }

    #[test]
    fn unfinished_and_invalid_samples_cannot_change_settings() {
        let mut run = Benchmark::default();
        for seconds in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MAX] {
            assert!(!run.frame(seconds));
        }
        assert!(run.measurements().is_empty());
        assert!(run.recommendation().is_none());
        measure(&mut run, 0.01);
        assert!(
            run.recommendation().is_none(),
            "cancellation is not a result"
        );
    }

    #[test]
    fn shader_compilation_overrun_never_shortens_measurement() {
        let mut run = Benchmark::default();
        assert!(!run.frame(20.0));
        for _ in 0..100 {
            assert!(!run.frame(0.01));
        }
        assert!(
            run.measurements().is_empty(),
            "one second is not a full sample"
        );
        while !run.frame(0.01) {}
        assert_eq!(run.measurements().len(), 1);
        assert_eq!(run.quality(), Some(GraphicsQuality::Medium));
    }

    #[test]
    fn repeated_stutters_fail_even_when_the_mean_is_fast() {
        let mut run = Benchmark::default();
        measure(&mut run, 0.01);
        for _ in 1..4 {
            assert!(!run.frame(WARMUP));
            let mut index = 0;
            loop {
                let done = run.frame(if index % 10 == 0 { 0.05 } else { 0.005 });
                index += 1;
                if done {
                    break;
                }
            }
        }
        assert_eq!(run.recommendation().unwrap().quality, GraphicsQuality::Low);
        assert!(run.measurements()[3].fps > 60.0);
    }
}
