use super::{ForceFeedback, ForceFeedbackDevice, RumbleState};
use std::{
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};

const OUTPUT_INTERVAL: Duration = Duration::from_millis(4);

/// Owns the thread; OS handles are created, used and dropped on that thread.
pub struct OutputWorker {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl OutputWorker {
    pub fn start(state: Arc<Mutex<RumbleState>>) -> std::io::Result<Self> {
        Self::spawn(state, || ForceFeedbackDevice::new(None))
    }

    fn spawn<T: ForceFeedback + 'static>(
        state: Arc<Mutex<RumbleState>>,
        open: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
    ) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("rowheel-force-output".into())
            .spawn(move || {
                let mut device = match open() {
                    Ok(device) if device.is_available() => device,
                    Ok(_) => return,
                    Err(err) => {
                        log::warn!("Force feedback unavailable: {err}");
                        return;
                    }
                };
                let mut last = RumbleState::default();
                while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(OUTPUT_INTERVAL) {
                    if !update(&state, &mut device, &mut last) {
                        break;
                    }
                }
                if let Err(err) = device.stop() {
                    log::error!("Could not stop force feedback: {err}");
                }
            })?;
        Ok(Self {
            stop: Some(tx),
            thread: Some(thread),
        })
    }
}

fn update(
    state: &Mutex<RumbleState>,
    device: &mut impl ForceFeedback,
    last: &mut RumbleState,
) -> bool {
    let Ok(sample) = state.lock().map(|value| value.clone()) else {
        log::error!("Force-feedback input unavailable; stopping output");
        return false;
    };
    if sample == *last {
        return true;
    }
    if let Err(err) = device.apply_rumble(&sample) {
        log::error!("Force-feedback write failed; stopping output: {err}");
        return false;
    }
    *last = sample;
    true
}

impl Drop for OutputWorker {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                log::error!("Force-feedback thread panicked");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[derive(Debug, PartialEq)]
    enum Event {
        Open,
        Apply(RumbleState),
        Stop,
    }
    struct Sink {
        log: mpsc::Sender<Event>,
        fail: bool,
    }
    impl ForceFeedback for Sink {
        fn apply_rumble(&mut self, rumble: &RumbleState) -> anyhow::Result<()> {
            self.log.send(Event::Apply(rumble.clone()))?;
            anyhow::ensure!(!self.fail, "test sink write failure");
            Ok(())
        }
        fn stop(&mut self) -> anyhow::Result<()> {
            self.log.send(Event::Stop)?;
            Ok(())
        }
        fn is_available(&self) -> bool {
            true
        }
    }
    fn launch(fail: bool) -> (OutputWorker, Arc<Mutex<RumbleState>>, mpsc::Receiver<Event>) {
        let state = Arc::new(Mutex::new(RumbleState::default()));
        let (log, events) = mpsc::channel();
        let worker = OutputWorker::spawn(state.clone(), move || {
            log.send(Event::Open)?;
            Ok(Sink { log, fail })
        })
        .unwrap();
        assert_eq!(next(&events), Event::Open);
        (worker, state, events)
    }
    fn next(events: &mpsc::Receiver<Event>) -> Event {
        events.recv_timeout(Duration::from_secs(2)).unwrap()
    }
    fn set(state: &Mutex<RumbleState>, large: f32, small: f32) -> RumbleState {
        let v = RumbleState {
            large_motor: large,
            small_motor: small,
        };
        *state.lock().unwrap() = v.clone();
        v
    }
    #[test]
    fn delivers_force_without_ui_updates_and_stops_on_owner_drop() {
        let (worker, state, events) = launch(false);
        assert_eq!(next_after(&state, &events, 0.4, 0.), 0.4);
        // The caller does not drive the application's redraw loop at all.
        assert_eq!(next_after(&state, &events, 0., 0.7), 0.);
        drop(worker);
        assert_eq!(next(&events), Event::Stop);
        assert!(events.recv().is_err());
    }
    fn next_after(
        state: &Mutex<RumbleState>,
        events: &mpsc::Receiver<Event>,
        large: f32,
        small: f32,
    ) -> f32 {
        let sample = set(state, large, small);
        assert_eq!(next(events), Event::Apply(sample));
        large
    }

    #[test]
    fn steady_rumble_is_not_spammed_or_expired() {
        let (worker, state, events) = launch(false);
        next_after(&state, &events, 0.65, 0.);
        assert!(matches!(
            events.recv_timeout(Duration::from_millis(70)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        next_after(&state, &events, 0., 0.); // game-supplied zero
        drop(worker);
        assert_eq!(next(&events), Event::Stop);
    }

    #[test]
    fn failed_write_stops_the_sink_without_rearming() {
        let (worker, state, events) = launch(true);
        next_after(&state, &events, 0.6, 0.);
        assert_eq!(next(&events), Event::Stop);
        set(&state, 0., 0.9);
        assert!(events.recv().is_err());
        drop(worker);
    }

    #[test]
    fn benchmark_headless_worker_dispatch_to_fake_sink() {
        let (worker, state, events) = launch(false);
        let mut microseconds = Vec::with_capacity(120);
        for i in 0..120 {
            let value = (1 + i % 16) as f32 / 16.;
            let start = Instant::now();
            next_after(&state, &events, value, 0.);
            microseconds.push(start.elapsed().as_micros());
        }
        microseconds.sort_unstable();
        let q = |n| microseconds[(microseconds.len() - 1) * n / 100];
        println!(
            "headless fake-sink handoff n=120 median={}us p95={}us p99={}us max={}us",
            q(50),
            q(95),
            q(99),
            microseconds.last().unwrap()
        );
        drop(worker);
        assert_eq!(next(&events), Event::Stop);
    }
}
