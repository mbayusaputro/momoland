use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, Sink};
use std::f32::consts::PI;

/// Notification sound style.
#[derive(Debug, Clone, Copy)]
pub enum ChimeKind {
    /// Soft single warm chime for H-5m compact alert.
    SoftReminder,
    /// Bright two-note "neko bell" chime for H-1m auto-popup.
    UrgentPopup,
}

/// Play a synthesized pleasant chime asynchronously on a background thread.
/// Pure Rust PCM synthesis — zero external audio files required.
pub fn play_chime(kind: ChimeKind) {
    std::thread::spawn(move || {
        if let Err(err) = play_chime_blocking(kind) {
            tracing::warn!("Could not play notification chime: {err}");
        }
    });
}

fn play_chime_blocking(kind: ChimeKind) -> anyhow::Result<()> {
    let sample_rate: u32 = 44_100;
    let samples = match kind {
        ChimeKind::SoftReminder => synthesize_notes(sample_rate, &[(659.25, 0.0, 0.35, 0.22)]),
        ChimeKind::UrgentPopup => synthesize_notes(
            sample_rate,
            &[
                (783.99, 0.00, 0.28, 0.28), // G5
                (1046.50, 0.14, 0.45, 0.30), // C6
                (1318.51, 0.28, 0.55, 0.22), // E6
            ],
        ),
    };

    let (_stream, stream_handle) = OutputStream::try_default()?;
    let sink = Sink::try_new(&stream_handle)?;
    let source = SamplesBuffer::new(1, sample_rate, samples);
    sink.append(source);
    sink.sleep_until_end();
    Ok(())
}

/// Synthesize warm bell-like harmonic tones with smooth attack & exponential decay.
fn synthesize_notes(sample_rate: u32, notes: &[(f32, f32, f32, f32)]) -> Vec<f32> {
    let total_duration = notes
        .iter()
        .map(|(_, start, dur, _)| start + dur)
        .fold(0.0_f32, f32::max);
    let total_samples = (total_duration * sample_rate as f32) as usize;
    let mut buf = vec![0.0_f32; total_samples];

    for &(freq, start_sec, dur_sec, amp) in notes {
        let start_idx = (start_sec * sample_rate as f32) as usize;
        let len = (dur_sec * sample_rate as f32) as usize;
        for i in 0..len {
            let idx = start_idx + i;
            if idx >= buf.len() {
                break;
            }
            let t = i as f32 / sample_rate as f32;
            // Fast smooth attack (8ms) + gentle exponential decay
            let attack = (t / 0.008).min(1.0);
            let decay = (-t * 6.5).exp();
            let env = attack * decay * amp;

            // Fundamental + soft 2nd harmonic for a bell-like timbre
            let wave = (2.0 * PI * freq * t).sin() + 0.25 * (2.0 * PI * freq * 2.0 * t).sin();
            buf[idx] = (buf[idx] + wave * env).clamp(-0.95, 0.95);
        }
    }

    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesizes_non_empty_chime_samples() {
        let samples = synthesize_notes(44_100, &[(783.99, 0.0, 0.2, 0.25)]);
        assert!(!samples.is_empty());
        assert!(samples.iter().any(|&s| s.abs() > 0.05));
    }
}
