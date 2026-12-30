//! Plays the sound. The clock of the sound card and ours never agree, so the sound runs up to 0.5 % faster or slower.
//! Without a sound device the game goes on silently and we look for one every two seconds.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::ErrorKind;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const WAITING: f64 = 0.06; // seconds of sound that should wait in the queue
const MOST: f64 = 0.25; // more than that is thrown away
const BEND: f64 = 0.005;

/// Sound on its way from the game to the sound card
#[derive(Default)]
pub struct Queue {
    waiting: VecDeque<[f32; 2]>,
    playing: bool,
    place: f64, // where we are between two samples of the game
    last: [f32; 2],
    level: f64, // smoothed length of the queue in seconds
    pub gaps: u32,
}

impl Queue {
    /// `samples`: left and right in turn, `rate` per second. `out` is the rate of the sound card.
    pub fn push(&mut self, samples: &[i16], rate: f64, out: f64) {
        let level = self.waiting.len() as f64 / out;
        if level > MOST {
            return;
        }
        self.level += (level - self.level) * 0.05;
        let bend = ((self.level - WAITING) / WAITING * BEND).clamp(-BEND, BEND);
        let step = rate / out * (1.0 + bend);
        for pair in samples.chunks_exact(2) {
            let next = [pair[0] as f32 / 32768.0, pair[1] as f32 / 32768.0];
            while self.place < 1.0 {
                let at = self.place as f32;
                self.waiting.push_back([0, 1].map(|side| self.last[side] + (next[side] - self.last[side]) * at));
                self.place += step;
            }
            self.place -= 1.0;
            self.last = next;
        }
    }

    /// The next sample for the sound card. After a gap it waits until enough is there again.
    pub fn pull(&mut self, out: f64) -> [f32; 2] {
        if !self.playing && self.waiting.len() as f64 / out < WAITING {
            return [0.0; 2];
        }
        self.playing = true;
        self.waiting.pop_front().unwrap_or_else(|| {
            self.playing = false;
            self.gaps += 1;
            [0.0; 2]
        })
    }

    /// The game pauses. That is no gap.
    pub fn clear(&mut self) {
        self.waiting.clear();
        self.playing = false;
        self.level = WAITING;
    }
}

struct Shared {
    queue: Mutex<Queue>,
    rate: AtomicU32, // of the sound card, 0 without one
    volume: AtomicU32, // percent
    stop: AtomicBool,
}

impl Shared {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(|broken| broken.into_inner())
    }
}

pub struct Sound {
    shared: Arc<Shared>,
}

impl Sound {
    pub fn new(volume: u32) -> Sound {
        let shared = Arc::new(Shared { queue: Mutex::default(), rate: AtomicU32::new(0), volume: AtomicU32::new(volume), stop: AtomicBool::new(false) });
        let own = shared.clone();
        std::thread::spawn(move || {
            while !own.stop.load(Relaxed) {
                let lost = Arc::new(AtomicBool::new(false));
                let stream = open(&own, lost.clone());
                while stream.is_ok() && !lost.load(Relaxed) && !own.stop.load(Relaxed) {
                    std::thread::sleep(Duration::from_millis(200));
                }
                own.rate.store(0, Relaxed);
                drop(stream);
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        Sound { shared }
    }

    pub fn play(&self, samples: &[i16], rate: f64) {
        let out = self.shared.rate.load(Relaxed);
        if out > 0 {
            self.shared.queue().push(samples, rate, out as f64);
        }
    }

    pub fn pause(&self) {
        self.shared.queue().clear();
    }

    pub fn volume(&self, percent: u32) {
        self.shared.volume.store(percent.min(100), Relaxed);
    }

    /// Is there a sound device, and how often was the queue empty?
    pub fn stats(&self) -> (bool, u32) {
        (self.shared.rate.load(Relaxed) > 0, self.shared.queue().gaps)
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
    }
}

fn open(shared: &Arc<Shared>, lost: Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error> {
    let device = cpal::default_host().default_output_device().ok_or(ErrorKind::DeviceNotAvailable)?;
    let config: cpal::StreamConfig = device.default_output_config()?.into();
    let (channels, out, own) = (config.channels as usize, config.sample_rate as f64, shared.clone());
    let rate = config.sample_rate;
    let mut loud = 0.0; // follows the volume slowly, a jump would click
    let stream = device.build_output_stream(config, move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
        let wanted = (own.volume.load(Relaxed) as f32 / 100.0).powi(2); // sounds even to the ear
        let mut queue = own.queue();
        for frame in data.chunks_mut(channels) {
            loud += (wanted - loud) * 0.002;
            let [left, right] = queue.pull(out).map(|value| value * loud);
            match frame {
                [one] => *one = (left + right) / 2.0,
                [first, second, rest @ ..] => {
                    (*first, *second) = (left, right);
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
    }, move |problem: cpal::Error| {
        if !matches!(problem.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
            lost.store(true, Relaxed);
        }
    }, None)?;
    stream.play()?;
    shared.queue().clear();
    shared.rate.store(rate, Relaxed);
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten minutes with a sound card whose clock is wrong by a few parts in a thousand
    #[test]
    fn different_clocks_do_not_make_gaps() {
        for (out, wrong) in [(48000.0, 1.003), (44100.0, 0.997), (96000.0, 1.0)] {
            let mut queue = Queue::default();
            let (mut time, mut due, mut card) = (0.0, 0.0, 0.0);
            while time < 600.0 {
                time += 0.001;
                if time >= due {
                    due += 1.0 / 59.826;
                    queue.push(&[1000; 1094], 32728.5, out);
                }
                if time >= card {
                    card += 0.01 / wrong;
                    (0..(out / 100.0) as usize).for_each(|_| { queue.pull(out); });
                }
            }
            let level = queue.waiting.len() as f64 / out;
            assert!(queue.gaps == 0 && level < 0.15, "{out} {wrong}: {} gaps, {level}", queue.gaps);
        }
    }

    #[test]
    fn a_tone_stays_a_tone() {
        let mut queue = Queue::default();
        let tone: Vec<i16> = (0..32728).flat_map(|i| [((i as f64 / 32728.5 * 440.0 * std::f64::consts::TAU).sin() * 20000.0) as i16; 2]).collect();
        tone.chunks(1094).for_each(|part| queue.push(part, 32728.5, 48000.0));
        let all: Vec<f32> = queue.waiting.iter().map(|pair| pair[0]).collect();
        let crossings = all.windows(2).filter(|two| two[0] < 0.0 && two[1] >= 0.0).count() as f64;
        let hertz = crossings / (all.len() as f64 / 48000.0);
        assert!((hertz - 440.0).abs() < 5.0, "{hertz}");
        assert!(all.iter().all(|value| value.abs() < 0.62));
    }

    #[test]
    fn a_pause_is_no_gap() {
        let mut queue = Queue::default();
        (0..10).for_each(|_| queue.push(&[5; 1094], 32728.5, 48000.0));
        assert!(queue.pull(48000.0)[0] > 0.0 || queue.pull(48000.0)[0] > 0.0);
        queue.clear();
        (0..1000).for_each(|_| assert_eq!(queue.pull(48000.0), [0.0; 2]));
        assert_eq!(queue.gaps, 0);
    }
}
