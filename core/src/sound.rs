//! WAV files, checked when they are loaded and made quieter when they are played.

use std::ops::Range;

pub struct Sound {
    wav: Vec<u8>,
    /// Where the samples are inside the file.
    pub samples: Range<usize>,
    pub channels: u16,
    /// Samples per second, for each channel.
    pub rate: u32,
}

impl Sound {
    pub fn parse(wav: Vec<u8>) -> Result<Self, &'static str> {
        const WRONG: &str = "must be an uncompressed 16-bit WAV file";
        let u16_at = |i: usize| wav.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let u32_at = |i: usize| wav.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
        if wav.get(..4) != Some(b"RIFF") || wav.get(8..12) != Some(b"WAVE") {
            return Err(WRONG);
        }
        let (mut at, mut format_ok, mut channels, mut rate) = (12, false, 0, 0);
        while let (Some(id), Some(size)) = (wav.get(at..at + 4), u32_at(at + 4)) {
            let start = at + 8;
            match id {
                b"fmt " => {
                    format_ok = u16_at(start) == Some(1) && u16_at(start + 14) == Some(16);
                    channels = u16_at(start + 2).unwrap_or(0);
                    rate = u32_at(start + 4).unwrap_or(0) as u32;
                }
                b"data" if format_ok && wav.len() - start >= size => {
                    return Ok(Self { samples: start..start + size / 2 * 2, channels, rate, wav });
                }
                _ => {}
            }
            at = start + size + size % 2;
        }
        Err(WRONG)
    }

    /// The whole file, with its samples scaled for a volume from 0 to 100.
    pub fn at_volume(&self, volume: u8) -> Vec<u8> {
        // Squared, because loudness is not heard in a straight line.
        let gain = (volume.min(100) as f32 / 100.0).powi(2);
        let mut wav = self.wav.clone();
        for sample in wav[self.samples.clone()].as_chunks_mut::<2>().0 {
            *sample = ((i16::from_le_bytes(*sample) as f32 * gain) as i16).to_le_bytes();
        }
        wav
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(bits: u16, samples: &[i16]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut out = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        out.extend(16u32.to_le_bytes());
        for v in [1u16, 1, 22050, 0, 44100, 0, 2, bits] {
            out.extend(v.to_le_bytes());
        }
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn volume_scales_only_the_samples() {
        let original = wav(16, &[1000, -1000, i16::MIN]);
        let sound = Sound::parse(original.clone()).unwrap();
        assert_eq!((sound.channels, sound.rate), (1, 22050));
        assert_eq!(sound.at_volume(100), original);
        assert_eq!(sound.at_volume(50), wav(16, &[250, -250, -8192]));
        assert_eq!(sound.at_volume(0), wav(16, &[0, 0, 0]));
    }

    #[test]
    fn unusable_files_are_refused() {
        let good = wav(16, &[1, 2, 3]);
        for bad in [wav(8, &[1]), good[..good.len() - 1].to_vec(), b"ID3 not a wav".to_vec(), Vec::new()] {
            assert!(Sound::parse(bad).is_err());
        }
    }
}
