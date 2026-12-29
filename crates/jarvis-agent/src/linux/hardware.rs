//! Hardware readings from procfs, sysfs and UPower. Only NVIDIA's driver has
//! nothing to read there, so its own tool is asked.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use tokio::{sync::Mutex, time};

use super::{
    bus::{self, Bus},
    run,
};
use crate::{Battery, Cpu, Disk, Error, Gpu, Hardware, Memory};

/// Several clients watching cost no more than one.
const FRESH: Duration = Duration::from_millis(900);
/// CPU usage is measured between two readings, at least this far apart.
const CPU_INTERVAL: Duration = Duration::from_millis(200);
const CPU_MAX_INTERVAL: Duration = Duration::from_secs(10);
/// Asking an NVIDIA GPU anything keeps it awake. One that is doing nothing is
/// left alone for a while, so that it can power down.
const IDLE_GPU_REST: Duration = Duration::from_secs(15);
const IDLE_GPU_MEMORY: u64 = 64 << 20;

#[derive(Default)]
pub struct Monitor(Mutex<State>);

#[derive(Default)]
struct State {
    latest: Option<(Instant, Hardware)>,
    cpu: Option<(Instant, CpuTimes)>,
    cards: Option<Vec<Card>>,
}

#[derive(Clone, Copy)]
struct CpuTimes {
    busy: u64,
    total: u64,
}

struct Card {
    /// In sysfs.
    device: PathBuf,
    name: String,
    nvidia: bool,
    idle_since: Option<(Instant, Gpu)>,
}

impl Monitor {
    pub async fn read(&self, system: &Bus) -> Result<Hardware, Error> {
        let mut state = self.0.lock().await;
        if let Some((at, hardware)) = &state.latest
            && at.elapsed() < FRESH
        {
            return Ok(hardware.clone());
        }

        let mut gpus = Vec::new();
        for card in state.cards.get_or_insert_with(find_cards) {
            gpus.push(card.read().await);
        }
        let hardware = Hardware {
            cpu: Cpu {
                name: cpu_name(),
                threads: std::thread::available_parallelism().map_or(1, usize::from),
                usage_percent: cpu_usage(&mut state.cpu).await,
                temperature_c: cpu_temperature(),
            },
            memory: parse_memory(&text("/proc/meminfo").unwrap_or_default()),
            gpus,
            disks: disks(),
            battery: battery(system).await,
        };
        state.latest = Some((Instant::now(), hardware.clone()));
        Ok(hardware)
    }
}

fn text(path: impl AsRef<Path>) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_owned())
}

fn number(path: impl AsRef<Path>) -> Option<f64> {
    text(path)?.parse().ok()
}

fn cpu_name() -> String {
    let info = text("/proc/cpuinfo").unwrap_or_default();
    let model = info.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == "model name").then(|| value.trim().to_owned())
    });
    model.unwrap_or_else(|| "CPU".into())
}

/// Leaves the newest reading behind for the next call to compare with.
async fn cpu_usage(last: &mut Option<(Instant, CpuTimes)>) -> Option<f64> {
    let read = || parse_cpu(&text("/proc/stat")?);
    let before = match last.filter(|(at, _)| at.elapsed() < CPU_MAX_INTERVAL) {
        Some((at, times)) => {
            time::sleep(CPU_INTERVAL.saturating_sub(at.elapsed())).await;
            times
        }
        None => {
            let times = read()?;
            time::sleep(CPU_INTERVAL).await;
            times
        }
    };
    let now = read()?;
    *last = Some((Instant::now(), now));
    let total = now.total.saturating_sub(before.total);
    let busy = now.busy.saturating_sub(before.busy);
    (total > 0).then(|| (busy as f64 * 100.0 / total as f64).min(100.0))
}

fn parse_cpu(stat: &str) -> Option<CpuTimes> {
    let times: Vec<u64> = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        // Later columns are already counted in the first ones.
        .take(8)
        .map_while(|time| time.parse().ok())
        .collect();
    let total = times.iter().sum();
    // Columns 3 and 4 are idle and waiting for a disk.
    let idle = times.get(3)? + times.get(4)?;
    Some(CpuTimes {
        busy: total - idle,
        total,
    })
}

fn cpu_temperature() -> Option<f64> {
    let sensors = fs::read_dir("/sys/class/hwmon").ok()?.flatten();
    sensors.map(|sensor| sensor.path()).find_map(|sensor| {
        let name = text(sensor.join("name"))?;
        matches!(
            name.as_str(),
            "k10temp" | "zenpower" | "coretemp" | "cpu_thermal"
        )
        .then(|| number(sensor.join("temp1_input")))?
        .map(|millidegrees| millidegrees / 1000.0)
    })
}

fn parse_memory(meminfo: &str) -> Memory {
    let bytes = |wanted: &str| {
        let line = meminfo.lines().find_map(|line| line.strip_prefix(wanted));
        let kilobytes = line.and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok());
        kilobytes.unwrap_or(0) * 1024
    };
    let (total, swap) = (bytes("MemTotal:"), bytes("SwapTotal:"));
    Memory {
        used_bytes: total.saturating_sub(bytes("MemAvailable:")),
        total_bytes: total,
        swap_used_bytes: swap.saturating_sub(bytes("SwapFree:")),
        swap_total_bytes: swap,
    }
}

/// Local disks, each once, however many times it is mounted.
fn disks() -> Vec<Disk> {
    let mounts = text("/proc/self/mounts").unwrap_or_default();
    let mut seen = HashSet::new();
    let mut disks = Vec::new();
    for line in mounts.lines() {
        let mut fields = line.split(' ');
        let (Some(source), Some(mount)) = (fields.next(), fields.next()) else {
            continue;
        };
        if !source.starts_with("/dev/")
            || source.starts_with("/dev/loop")
            || !seen.insert(source.to_owned())
        {
            continue;
        }
        let mount = mount.replace("\\040", " ");
        if let Ok(stat) = rustix::fs::statvfs(mount.as_str()) {
            let total = stat.f_blocks * stat.f_frsize;
            disks.push(Disk {
                used_bytes: total.saturating_sub(stat.f_bfree * stat.f_frsize),
                total_bytes: total,
                mount,
            });
        }
    }
    disks.sort_by(|a, b| a.mount.cmp(&b.mount));
    disks
}

fn find_cards() -> Vec<Card> {
    let devices = fs::read_dir("/sys/bus/pci/devices").into_iter().flatten();
    let mut cards: Vec<Card> = devices
        .flatten()
        .map(|entry| entry.path())
        .filter(|device| text(device.join("class")).is_some_and(|c| c.starts_with("0x03")))
        .filter_map(|device| {
            let (name, nvidia) = match text(device.join("vendor"))?.as_str() {
                "0x10de" => {
                    let address = device.file_name()?.to_str()?;
                    let info = text(format!("/proc/driver/nvidia/gpus/{address}/information"));
                    let model = info.as_deref().and_then(|info| {
                        let line = info.lines().find_map(|l| l.strip_prefix("Model:"))?;
                        Some(line.trim().to_owned())
                    });
                    (model.unwrap_or_else(|| "NVIDIA GPU".into()), true)
                }
                "0x1002" => ("AMD Radeon".into(), false),
                "0x8086" => ("Intel graphics".into(), false),
                _ => return None,
            };
            Some(Card {
                device,
                name,
                nvidia,
                idle_since: None,
            })
        })
        .collect();
    // The one that runs models first.
    cards.sort_by_key(|card| !card.nvidia);
    cards
}

impl Card {
    async fn read(&mut self) -> Gpu {
        let gpu = Gpu {
            name: self.name.clone(),
            ..Gpu::default()
        };
        if text(self.device.join("power/runtime_status")).as_deref() == Some("suspended") {
            self.idle_since = None;
            return Gpu {
                asleep: true,
                ..gpu
            };
        }
        if !self.nvidia {
            return self.read_sysfs(gpu);
        }
        if let Some((at, gpu)) = &self.idle_since
            && at.elapsed() < IDLE_GPU_REST
        {
            return gpu.clone();
        }
        let address = self.device.file_name().unwrap_or_default();
        let output = run(
            "nvidia-smi",
            &[
                "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw",
                "--format=csv,noheader,nounits",
                "--id",
                &address.to_string_lossy(),
            ],
        )
        .await;
        let gpu = match output {
            Ok(output) => parse_nvidia(&output, gpu),
            // Resting too, so that a broken driver is not asked all the time.
            Err(error) => {
                eprintln!("[jarvis-agent] GPU not readable: {error}");
                gpu
            }
        };
        let idle = gpu.usage_percent.unwrap_or(0.0) == 0.0
            && gpu.memory_used_bytes.unwrap_or(0) < IDLE_GPU_MEMORY;
        self.idle_since = idle.then(|| (Instant::now(), gpu.clone()));
        gpu
    }

    fn read_sysfs(&self, gpu: Gpu) -> Gpu {
        let value = |file: &str| number(self.device.join(file));
        let sensor = fs::read_dir(self.device.join("hwmon"))
            .ok()
            .and_then(|mut sensors| sensors.next()?.ok())
            .map(|sensor| sensor.path());
        let sensor = |file: &str| number(sensor.as_ref()?.join(file));
        Gpu {
            usage_percent: value("gpu_busy_percent"),
            memory_used_bytes: value("mem_info_vram_used").map(|bytes| bytes as u64),
            memory_total_bytes: value("mem_info_vram_total").map(|bytes| bytes as u64),
            temperature_c: sensor("temp1_input").map(|millidegrees| millidegrees / 1000.0),
            power_watts: sensor("power1_average").map(|microwatts| microwatts / 1e6),
            ..gpu
        }
    }
}

fn parse_nvidia(output: &str, gpu: Gpu) -> Gpu {
    // Values it does not know are "[N/A]".
    let mut fields = output
        .lines()
        .next()
        .unwrap_or_default()
        .split(',')
        .map(|field| field.trim().parse::<f64>().ok());
    let mut next = || fields.next().flatten();
    let bytes = |mebibytes: f64| (mebibytes as u64) << 20;
    Gpu {
        usage_percent: next(),
        memory_used_bytes: next().map(bytes),
        memory_total_bytes: next().map(bytes),
        temperature_c: next(),
        power_watts: next(),
        ..gpu
    }
}

/// None without a battery, or without UPower.
async fn battery(system: &Bus) -> Option<Battery> {
    let device = (
        "org.freedesktop.UPower",
        "/org/freedesktop/UPower/devices/DisplayDevice",
        "org.freedesktop.UPower.Device",
    );
    let connection = system.system().await.ok()?;
    let mut p = bus::properties(&connection, device).await.ok()?;
    if !bus::get::<bool>(&mut p, "IsPresent")? {
        return None;
    }
    let state = match bus::get::<u32>(&mut p, "State").unwrap_or(0) {
        1 => "charging",
        2 | 3 => "discharging",
        4 => "full",
        5 | 6 => "not charging",
        _ => "unknown",
    };
    let seconds = match state {
        "charging" => bus::get::<i64>(&mut p, "TimeToFull"),
        "discharging" => bus::get::<i64>(&mut p, "TimeToEmpty"),
        _ => None,
    };
    Some(Battery {
        percent: bus::get(&mut p, "Percentage")?,
        state,
        minutes_left: seconds.filter(|s| *s > 0).map(|s| s / 60),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_idle_time_as_idle() {
        let times = parse_cpu("cpu  10 0 20 60 10 0 0 0 5 5\ncpu0 1 2").unwrap();
        assert_eq!((times.busy, times.total), (30, 100));
        assert!(parse_cpu("").is_none());
    }

    #[test]
    fn reads_nvidia_values_that_may_be_missing() {
        let gpu = parse_nvidia("7, 2048, 8188, 49, [N/A]\n", Gpu::default());
        assert_eq!(gpu.usage_percent, Some(7.0));
        assert_eq!(gpu.memory_used_bytes, Some(2 << 30));
        assert_eq!(gpu.temperature_c, Some(49.0));
        assert_eq!(gpu.power_watts, None);
        assert_eq!(parse_nvidia("", Gpu::default()), Gpu::default());
    }

    #[test]
    fn counts_reclaimable_memory_as_free() {
        let memory = parse_memory("MemTotal: 100 kB\nMemFree: 1 kB\nMemAvailable: 40 kB");
        assert_eq!(memory.used_bytes, 60 * 1024);
        assert_eq!(memory.swap_total_bytes, 0);
    }
}
