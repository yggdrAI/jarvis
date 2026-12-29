//! PipeWire, through WirePlumber's own control tool. Linking to PipeWire would
//! need its C headers and a thread for its event loop.

use serde_json::Value;

use super::run;
use crate::{Audio, AudioDevice, AudioTarget, Error};

fn node(target: AudioTarget) -> &'static str {
    match target {
        AudioTarget::Output => "@DEFAULT_AUDIO_SINK@",
        AudioTarget::Input => "@DEFAULT_AUDIO_SOURCE@",
    }
}

pub async fn read() -> Result<Audio, Error> {
    let (output, input) = tokio::join!(device(AudioTarget::Output), device(AudioTarget::Input));
    match (output, input) {
        (Err(error @ Error::Unavailable(_)), _) => Err(error),
        (Err(error), Err(_)) => {
            eprintln!("[jarvis-agent] no audio: {error}");
            Err(Error::Unavailable(
                "PipeWire is not running, or has no devices.".into(),
            ))
        }
        // Having no microphone is normal.
        (output, input) => Ok(Audio {
            output: output.ok(),
            input: input.ok(),
        }),
    }
}

async fn device(target: AudioTarget) -> Result<AudioDevice, Error> {
    let (volume, details) = (["get-volume", node(target)], ["inspect", node(target)]);
    let (volume, details) = tokio::join!(run("wpctl", &volume), run("wpctl", &details));
    parse(&volume?, &details?).ok_or_else(|| Error::Failed("unexpected output of wpctl".into()))
}

fn parse(volume: &str, details: &str) -> Option<AudioDevice> {
    let (level, rest) = volume
        .trim()
        .strip_prefix("Volume: ")
        .map(|v| v.split_once(' ').unwrap_or((v, "")))?;
    let name = details.lines().find_map(|line| {
        let value = line.split_once("node.description = ")?.1;
        Some(value.trim().trim_matches('"').to_owned())
    });
    Some(AudioDevice {
        name: name.unwrap_or_else(|| "Default device".into()),
        volume_percent: (level.parse::<f64>().ok()? * 100.0).round() as u32,
        muted: rest.contains("MUTED"),
    })
}

pub async fn volume(target: AudioTarget, percent: u32) -> Result<Value, Error> {
    let level = format!("{percent}%");
    run("wpctl", &["set-volume", node(target), &level]).await?;
    state(target).await
}

pub async fn mute(target: AudioTarget, muted: bool) -> Result<Value, Error> {
    let muted = if muted { "1" } else { "0" };
    run("wpctl", &["set-mute", node(target), muted]).await?;
    state(target).await
}

/// Reports what was really set.
async fn state(target: AudioTarget) -> Result<Value, Error> {
    serde_json::to_value(device(target).await?).map_err(|e| Error::Failed(e.to_string()))
}

#[test]
fn reads_volume_and_name() {
    let details = "id 1\n  * node.description = \"Built-in Speaker\"\n";
    let device = parse("Volume: 0.74 [MUTED]\n", details).unwrap();
    assert_eq!(device.name, "Built-in Speaker");
    assert_eq!((device.volume_percent, device.muted), (74, true));
    assert!(!parse("Volume: 1.00", "").unwrap().muted);
    assert!(parse("Node not found", "").is_none());
}
