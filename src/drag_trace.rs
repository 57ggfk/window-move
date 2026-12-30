//! Opt-in layout drag timings. Only durations and counts leave the process.
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default, Clone)]
pub(crate) struct Trace(Option<Arc<Mutex<Samples>>>);

struct Samples {
    start: Instant,
    stages: BTreeMap<&'static str, Vec<Duration>>,
    applied: Option<Instant>,
    release: Option<Instant>,
    preview: Option<(usize, u64)>,
}

pub(crate) struct Timer<'a> {
    samples: &'a Mutex<Samples>,
    stage: &'static str,
    start: Instant,
}

impl Drop for Timer<'_> {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed();
        let mut data = self.samples.lock().unwrap();
        data.stages.entry(self.stage).or_default().push(elapsed);
    }
}

impl Trace {
    pub fn from_env() -> Self {
        if std::env::var_os("WINDOW_MOVE_DRAG_TRACE").is_some() {
            Self::record()
        } else {
            Self::default()
        }
    }

    pub fn record() -> Self {
        Self(Some(Arc::new(Mutex::new(Samples {
            start: Instant::now(),
            stages: BTreeMap::new(),
            applied: None,
            release: None,
            preview: None,
        }))))
    }

    pub fn timer(&self, stage: &'static str) -> Option<Timer<'_>> {
        let samples = self.0.as_deref()?;
        Some(Timer {
            samples,
            stage,
            start: Instant::now(),
        })
    }

    pub fn measure<T>(&self, name: &'static str, run: impl FnOnce() -> T) -> T {
        let _timer = self.timer(name);
        run()
    }

    pub fn applied(&self, input: Instant) {
        if let Some(samples) = &self.0 {
            samples.lock().unwrap().applied = Some(input);
        }
    }

    pub fn drawn(&self) {
        if let Some(samples) = &self.0 {
            let mut data = samples.lock().unwrap();
            if let Some(input) = data.applied.take() {
                data.stages
                    .entry("input_draw")
                    .or_default()
                    .push(input.elapsed());
            }
        }
    }

    pub fn release(&self) {
        if let Some(samples) = &self.0 {
            samples
                .lock()
                .unwrap()
                .release
                .get_or_insert_with(Instant::now);
        }
    }

    pub fn wait_for(&self, hwnd: usize, generation: u64) {
        if let Some(samples) = &self.0 {
            samples.lock().unwrap().preview = Some((hwnd, generation));
        }
    }

    pub fn ready(&mut self, hwnd: usize, generation: u64) {
        let Some(samples) = &self.0 else { return };
        let mut data = samples.lock().unwrap();
        if data.preview != Some((hwnd, generation)) {
            return;
        }
        if let Some(release) = data.release.take() {
            data.stages
                .entry("release_preview")
                .or_default()
                .push(release.elapsed());
        }
        drop(data);
        if let Some(path) = std::env::var_os("WINDOW_MOVE_DRAG_TRACE") {
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = file.write_all(self.report().as_bytes());
            }
        }
        self.0 = None;
    }

    pub fn awaiting_preview(&self, current: impl FnOnce(usize) -> Option<u64>) -> bool {
        let Some(samples) = &self.0 else { return false };
        samples
            .lock()
            .unwrap()
            .preview
            .is_some_and(|(hwnd, generation)| current(hwnd) == Some(generation))
    }

    pub fn report(&self) -> String {
        let mut data = self.0.as_ref().unwrap().lock().unwrap();
        let seconds = data.start.elapsed().as_secs_f64();
        let mut report =
            format!("drag seconds={seconds:.4} stage n p50_ms p95_ms >16.7% >50% calls/s\n");
        for (name, values) in &mut data.stages {
            values.sort_unstable();
            let n = values.len();
            let percentile = |p: usize| values[(n * p).div_ceil(100) - 1].as_secs_f64() * 1000.;
            let over = |us| {
                values
                    .iter()
                    .filter(|&&d| d > Duration::from_micros(us))
                    .count() as f64
                    * 100.
                    / n as f64
            };
            report.push_str(&format!(
                "{name} {n} {:.4} {:.4} {:.2} {:.2} {:.2}\n",
                percentile(50),
                percentile(95),
                over(16700),
                over(50000),
                n as f64 / seconds
            ));
        }
        report
    }
}
