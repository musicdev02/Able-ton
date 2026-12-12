//! Sound card output through cpal.
//!
//! A container or a server often has no sound card. Every call here returns a `Result`, so the
//! app can show "no audio device" instead of failing to start.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// What the default output can do.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Look at the default output device without opening a stream.
pub fn probe() -> Result<DeviceInfo, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| "no default output device".to_string())?;
    let name = device
        .name()
        .unwrap_or_else(|_| "unnamed device".to_string());
    let config = device
        .default_output_config()
        .map_err(|err| format!("no output config: {err}"))?;
    Ok(DeviceInfo {
        name,
        sample_rate: config.sample_rate().0,
        channels: config.channels(),
    })
}

/// A running output stream that plays silence. The handle keeps the stream alive.
pub struct Output {
    _stream: cpal::Stream,
    pub info: DeviceInfo,
}

impl Output {
    /// Open the default output and start a silent stream.
    pub fn open() -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no default output device".to_string())?;
        let name = device
            .name()
            .unwrap_or_else(|_| "unnamed device".to_string());
        let supported = device
            .default_output_config()
            .map_err(|err| format!("no output config: {err}"))?;
        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels();
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| data.fill(0.0),
                |err| eprintln!("audio: stream error: {err}"),
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| data.fill(0),
                |err| eprintln!("audio: stream error: {err}"),
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config,
                move |data: &mut [u16], _| data.fill(u16::MAX / 2),
                |err| eprintln!("audio: stream error: {err}"),
                None,
            ),
            other => return Err(format!("unsupported sample format: {other:?}")),
        }
        .map_err(|err| format!("cannot open the output stream: {err}"))?;
        stream
            .play()
            .map_err(|err| format!("cannot start the output stream: {err}"))?;
        Ok(Self {
            _stream: stream,
            info: DeviceInfo {
                name,
                sample_rate,
                channels,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_reports_a_device_or_a_reason() {
        match probe() {
            Ok(info) => {
                assert!(!info.name.is_empty());
                assert!(info.channels > 0);
                assert!(info.sample_rate >= 8_000);
            }
            Err(reason) => assert!(!reason.is_empty()),
        }
    }
}
