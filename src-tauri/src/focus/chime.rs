//! The sound of a timer that is over: a soft chime of three rising bells,
//! twice. It is made here, so no sound file has to be shipped.

use std::f32::consts::TAU;

const RATE: u32 = 22_050;
const SECONDS: f32 = 3.6;
const COMPLETION_SECONDS: f32 = 1.2;
/// When each bell is struck, and its pitch: an E major chord.
const BELLS: [(f32, f32); 3] = [(0.0, 659.26), (0.17, 830.61), (0.34, 987.77)];
const STRUCK_AGAIN_AFTER: f32 = 1.5;
/// How loud it gets, of the most there is.
const LOUDNESS: f32 = 0.6;
/// The end fades out, so that it does not click.
const FADE: f32 = 0.15;

/// A bell `t` seconds after it was struck: its note, and two partials that die sooner.
fn bell(pitch: f32, t: f32) -> f32 {
    let wave = |times: f32| (TAU * pitch * times * t).sin();
    let struck = (t / 0.006).min(1.0);
    struck * (-3.6 * t).exp() * (wave(1.0) + 0.35 * (-3.0 * t).exp() * wave(2.0) + 0.14 * (-7.0 * t).exp() * wave(3.01))
}

fn samples() -> Vec<i16> {
    samples_for(SECONDS, &[0.0, STRUCK_AGAIN_AFTER])
}

fn samples_for(seconds: f32, strikes: &[f32]) -> Vec<i16> {
    let rate = RATE as f32;
    let mut mix = vec![0.0f32; (rate * seconds) as usize];
    for &again in strikes {
        for (at, pitch) in BELLS {
            let from = ((again + at) * rate) as usize;
            for (i, sample) in mix.iter_mut().skip(from).enumerate() {
                *sample += bell(pitch, i as f32 / rate);
            }
        }
    }
    let loudest = mix.iter().fold(f32::EPSILON, |most, s| most.max(s.abs()));
    let length = mix.len();
    mix.iter()
        .enumerate()
        .map(|(i, s)| {
            let left = (length - 1 - i) as f32 / rate;
            (s / loudest * LOUDNESS * (left / FADE).min(1.0) * f32::from(i16::MAX)) as i16
        })
        .collect()
}

fn wav_file(samples: &[i16]) -> Vec<u8> {
    let bytes = (samples.len() * 2) as u32;
    let mut file = Vec::with_capacity(44 + samples.len() * 2);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + bytes).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16u32.to_le_bytes());
    // PCM, one channel
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&RATE.to_le_bytes());
    file.extend_from_slice(&(RATE * 2).to_le_bytes());
    file.extend_from_slice(&2u16.to_le_bytes());
    file.extend_from_slice(&16u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&bytes.to_le_bytes());
    for sample in samples {
        file.extend_from_slice(&sample.to_le_bytes());
    }
    file
}

/// A mono 16 bit WAV file.
pub(super) fn wav() -> Vec<u8> {
    wav_file(&samples())
}

pub(super) fn completion_wav() -> Vec<u8> {
    wav_file(&samples_for(COMPLETION_SECONDS, &[0.0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_a_whole_wav_file() {
        let file = wav();
        let u32_at = |i: usize| u32::from_le_bytes(file[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((&file[0..4], &file[8..16], &file[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
        assert_eq!(u32_at(4), file.len() - 8);
        assert_eq!(u32_at(40), file.len() - 44);
        assert_eq!(u32_at(24), RATE as usize);
        assert_eq!(file.len() - 44, (RATE as f32 * SECONDS) as usize * 2);
    }

    #[test]
    fn completion_chime_is_short_and_fades_out() {
        let file = completion_wav();
        let samples = &file[44..];
        let last = i16::from_le_bytes(samples[samples.len() - 2..].try_into().unwrap());
        assert_eq!(
            file.len() - 44,
            (RATE as f32 * COMPLETION_SECONDS) as usize * 2
        );
        assert!(last.abs() < 50);
    }

    #[test]
    fn it_is_loud_enough_never_distorts_and_does_not_click() {
        let samples = samples();
        let loudest = samples.iter().map(|s| i32::from(s.abs())).max().unwrap();
        let most = (f32::from(i16::MAX) * LOUDNESS) as i32;
        assert!((most - 2..=most).contains(&loudest), "{loudest}");
        assert!(samples[0].abs() < 50 && samples.last().unwrap().abs() < 50);
        // nothing jumps from one sample to the next, as a cut-off wave would
        let jump = samples.windows(2).map(|w| (i32::from(w[0]) - i32::from(w[1])).abs()).max().unwrap();
        assert!(jump < most * 2 / 3, "{jump} of {most}");
        // both times are heard
        let energy = |from: f32, to: f32| -> f64 {
            samples[(from * RATE as f32) as usize..(to * RATE as f32) as usize].iter().map(|s| f64::from(*s).powi(2)).sum()
        };
        assert!(energy(1.5, 1.9) > 4.0 * energy(1.1, 1.5), "the second time stands out from the first dying away");
    }
}
