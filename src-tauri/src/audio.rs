//! Stereo PCM cache. All clip times are seconds. Editing never mutates the source.
use crate::files;
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{
    fs::File,
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};
use symphonia::core::{
    codecs::registry::CodecRegistry,
    common::Tier,
    formats::{probe::Hint, TrackType},
    io::MediaSourceStream,
};

pub const RATE: u32 = 48000;
const BYTES: u64 = 8;

pub fn asset(dir: &Path, id: &str, ext: &str) -> Result<std::path::PathBuf> {
    ensure!(uuid::Uuid::parse_str(id)?.to_string() == id, "invalidPath");
    files::child(dir, &format!("{id}.{ext}"))
}
pub fn decode(dir: &Path, id: &str) -> Result<f64> {
    let input = File::open(asset(dir, id, "source")?)?;
    let stream = MediaSourceStream::new(Box::new(input), Default::default());
    let mut format = symphonia::default::get_probe().probe(
        &Hint::new(),
        stream,
        Default::default(),
        Default::default(),
    )?;
    let track = format
        .default_track(TrackType::Audio)
        .context("unsupportedAudio")?;
    let track_id = track.id;
    let mut registry = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut registry);
    registry.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
    let mut decoder = registry.make_audio_decoder(
        track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .context("unsupportedAudio")?,
        &Default::default(),
    )?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let mut out = BufWriter::new(&mut tmp);
    let mut samples = Vec::new();
    let mut previous = [0.0f32; 2];
    let mut phase = 0u64;
    let mut frames = 0u64;
    while let Some(packet) = format.next_packet()? {
        if packet.track_id != track_id {
            continue;
        }
        let buf = decoder.decode(&packet)?;
        let channels = buf.spec().channels().count();
        let rate = buf.spec().rate() as u64;
        ensure!(channels > 0 && rate >= 1000, "unsupportedAudio");
        samples.resize(buf.samples_interleaved(), 0f32);
        buf.copy_to_slice_interleaved(&mut samples);
        for frame in samples.chunks_exact(channels) {
            let current = [frame[0], frame[1.min(channels - 1)]];
            if frames == 0 {
                previous = current;
            }
            while phase < RATE as u64 {
                let t = phase as f32 / RATE as f32;
                for ch in 0..2 {
                    let sample = previous[ch] * (1. - t) + current[ch] * t;
                    out.write_all(&sample.to_le_bytes())?;
                }
                frames += 1;
                phase += rate;
            }
            phase -= RATE as u64;
            previous = current;
        }
    }
    ensure!(frames > 0, "unsupportedAudio");
    out.flush()?;
    drop(out);
    tmp.persist(asset(dir, id, "pcm")?)?;
    Ok(frames as f64 / RATE as f64)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    asset: String,
    from: f64,
    to: f64,
    speed: f64,
    gain: f32,
    fade_in: f64,
    fade_out: f64,
    normalize: bool,
}
fn frames(seconds: f64) -> u64 {
    (seconds * RATE as f64).round() as u64
}

fn blocks(
    file: &mut File,
    start: u64,
    end: u64,
    mut process: impl FnMut(&[f32]) -> Result<()>,
) -> Result<()> {
    ensure!(
        start < end && end <= file.metadata()?.len() / BYTES,
        "invalidRange"
    );
    file.seek(SeekFrom::Start(start * BYTES))?;
    let mut left = end - start;
    let mut bytes = vec![0u8; 65536];
    let mut samples = vec![0f32; 16384];
    while left > 0 {
        let n = left.min(8192);
        let part = &mut bytes[..(n * BYTES) as usize];
        file.read_exact(part)?;
        let pcm = &mut samples[..(n * 2) as usize];
        for (s, b) in pcm.iter_mut().zip(part.as_chunks::<4>().0) {
            *s = f32::from_le_bytes(*b);
        }
        process(pcm)?;
        left -= n;
    }
    Ok(())
}

pub fn render(dir: &Path, clips: Vec<Clip>) -> Result<Vec<f32>> {
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let mut out = BufWriter::new(&mut tmp);
    let mut peaks = Vec::new();
    let mut count = 0u64;
    for clip in clips {
        ensure!(
            (0.5..=2.).contains(&clip.speed)
                && clip.from >= 0.
                && clip.to > clip.from
                && (0.0..=10.).contains(&clip.gain),
            "invalidRange"
        );
        let mut file = File::open(asset(dir, &clip.asset, "pcm")?)?;
        let start = frames(clip.from);
        let end = frames(clip.to);
        let length = frames((clip.to - clip.from) / clip.speed);
        let mut gain = clip.gain;
        if clip.normalize {
            let mut peak = 0f32;
            blocks(&mut file, start, end, |v| {
                peak = v.iter().fold(peak, |m, v| m.max(v.abs()));
                Ok(())
            })?;
            if peak > 0. {
                gain *= 0.98 / peak;
            }
        }
        let mut position = 0u64;
        let mut output = |samples: &[f32]| -> Result<()> {
            for frame in samples.as_chunks::<2>().0 {
                if position >= length {
                    break;
                }
                let fade = |n: u64, d: f64| {
                    if d <= 0. {
                        1.
                    } else {
                        (n as f64 / (d * RATE as f64)).min(1.) as f32
                    }
                };
                let scale = gain
                    * fade(position, clip.fade_in)
                    * fade(length - position - 1, clip.fade_out);
                if count.is_multiple_of(480) {
                    peaks.push(0f32);
                }
                for s in frame {
                    let value = (*s * scale).clamp(-1., 1.);
                    let peak = peaks.last_mut().unwrap();
                    *peak = peak.max(value.abs());
                    out.write_all(&value.to_le_bytes())?;
                }
                position += 1;
                count += 1;
            }
            Ok(())
        };
        if clip.speed == 1. {
            blocks(&mut file, start, end, &mut output)?;
        } else {
            let mut stretch = wsola::TimeStretch::new(RATE.try_into()?, 2u16.try_into()?)?;
            stretch.set_tempo(clip.speed as f32);
            blocks(&mut file, start, end, |samples| {
                stretch.push(samples);
                output(&stretch.pull(stretch.available()).collect::<Vec<_>>())
            })?;
            output(&stretch.flush().collect::<Vec<_>>())?;
        }
        while position < length {
            if count.is_multiple_of(480) {
                peaks.push(0.);
            }
            out.write_all(&[0; 8])?;
            position += 1;
            count += 1;
        }
    }
    out.flush()?;
    drop(out);
    tmp.persist(files::child(dir, "preview.pcm")?)?;
    Ok(peaks)
}

pub fn chunk(dir: &Path, start: u64) -> Result<Vec<u8>> {
    let mut f = File::open(files::child(dir, "preview.pcm")?)?;
    f.seek(SeekFrom::Start(
        start.checked_mul(BYTES).context("invalidRange")?,
    ))?;
    let mut data = Vec::new();
    f.take(BYTES * RATE as u64 * 4).read_to_end(&mut data)?;
    Ok(data)
}

pub fn export(
    dir: &Path,
    dest: &mut File,
    from: f64,
    to: f64,
    mp3: bool,
    quality: u32,
) -> Result<()> {
    let mut input = File::open(files::child(dir, "preview.pcm")?)?;
    let start = frames(from);
    let end = frames(to).min(input.metadata()?.len() / BYTES);
    if mp3 {
        ensure!(matches!(quality, 128 | 192 | 256 | 320), "invalidQuality");
        let mut encoder = rusty_mp3::Mp3Encoder::new(rusty_mp3::Mp3EncoderConfig {
            bitrate_kbps: quality,
            ..Default::default()
        });
        blocks(&mut input, start, end, |chunk| {
            encoder.push_pcm_f32(chunk, 2, RATE)?;
            while let Ok(bytes) = encoder.next_packet() {
                dest.write_all(&bytes)?;
            }
            Ok(())
        })?;
        encoder.finish();
        while let Ok(bytes) = encoder.next_packet() {
            dest.write_all(&bytes)?;
        }
        if let Some(tag) = encoder.lame_tag_frame() {
            dest.rewind()?;
            dest.write_all(tag)?;
        }
    } else {
        ensure!(matches!(quality, 16 | 24), "invalidQuality");
        let mut writer = hound::WavWriter::new(
            BufWriter::new(dest),
            hound::WavSpec {
                channels: 2,
                sample_rate: RATE,
                bits_per_sample: quality as u16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        let max = ((1u32 << (quality - 1)) - 1) as f32;
        blocks(&mut input, start, end, |v| {
            for sample in v {
                writer.write_sample((sample * max).round() as i32)?;
            }
            Ok(())
        })?;
        writer.finalize()?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_and_exports_keep_pitch_and_source() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let id = uuid::Uuid::new_v4().to_string();
        let source = asset(dir, &id, "source")?;
        let mut wav = hound::WavWriter::create(
            &source,
            hound::WavSpec {
                channels: 1,
                sample_rate: RATE,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )?;
        for i in 0..RATE {
            let value = (i as f32 * 440. * std::f32::consts::TAU / RATE as f32).sin();
            wav.write_sample((value * 10000.) as i16)?;
        }
        wav.finalize()?;
        let before = std::fs::read(&source)?;
        let to = decode(dir, &id)?;
        assert_eq!(to, 1.);
        let peaks = render(
            dir,
            vec![Clip {
                asset: id,
                from: 0.,
                to,
                speed: 2.,
                gain: 1.,
                fade_in: 0.,
                fade_out: 0.,
                normalize: true,
            }],
        )?;
        assert_eq!(peaks.len(), 50);
        let samples = chunk(dir, 0)?;
        assert_eq!(samples.len(), RATE as usize * 4);
        let pcm = samples
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(b[0..4].try_into().unwrap()))
            .collect::<Vec<_>>();
        let crossings = pcm.windows(2).filter(|s| s[0] < 0. && s[1] >= 0.).count();
        assert!((200..=235).contains(&crossings), "{crossings}");
        for depth in [16, 24] {
            let mut output = tempfile::tempfile()?;
            export(dir, &mut output, 0.1, 0.3, false, depth)?;
            output.rewind()?;
            let wav = hound::WavReader::new(output)?;
            assert_eq!(wav.duration(), 9600);
            assert_eq!(wav.spec().bits_per_sample, depth as u16);
        }
        let mp3 = uuid::Uuid::new_v4().to_string();
        export(
            dir,
            &mut File::create(asset(dir, &mp3, "source")?)?,
            0.,
            0.5,
            true,
            192,
        )?;
        let seconds = decode(dir, &mp3)?;
        assert!((0.45..0.6).contains(&seconds), "{seconds}");
        assert_eq!(before, std::fs::read(&source)?);
        Ok(())
    }
}
