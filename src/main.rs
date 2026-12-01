mod profiles;

use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const FADE_DURATION: Duration = Duration::from_millis(750);
const FADE_INTERVAL: Duration = Duration::from_millis(25);
const DEFAULT_FRAMEWORK_TOOL: &str = "/usr/bin/framework_tool";

struct PowerLed {
    tool: String,
    last_level: Option<&'static str>,
}

impl PowerLed {
    fn supported() -> bool {
        fs::read_to_string("/sys/class/dmi/id/sys_vendor")
            .is_ok_and(|vendor| vendor.trim() == "Framework")
            && fs::read_to_string("/sys/class/dmi/id/product_name")
                .is_ok_and(|product| product.trim() == "Laptop 13 (AMD Ryzen 7040Series)")
    }

    fn set_for_target(&mut self, percent: u8) -> io::Result<()> {
        // The AMD 7040 EC advertises a sysfs LED range of 0–100 but treats
        // every nonzero write as on. The dedicated EC command selects the
        // firmware's three levels while leaving the chromeos-auto trigger in charge.
        let level = match percent {
            0..=35 => "low",
            36..=70 => "medium",
            _ => "high",
        };
        if self.last_level == Some(level) {
            return Ok(());
        }
        let status = Command::new("sudo")
            .args([
                "-n",
                "--",
                &self.tool,
                "--driver",
                "cros-ec",
                "--fp-led-level",
                level,
            ])
            .stdout(Stdio::null())
            .status()?;
        if !status.success() {
            return Err(io::Error::other(format!("framework_tool failed: {status}")));
        }
        self.last_level = Some(level);
        Ok(())
    }
}

fn lux_reading(line: &str) -> Option<f64> {
    let line = line.trim();
    let value = if let Some(update) = line.strip_prefix("Light changed: ") {
        update.strip_suffix(" (lux)")?
    } else {
        line.strip_prefix("=== Has ambient light sensor (value: ")?
            .strip_suffix(", unit: lux)")?
    };
    let lux: f64 = value.parse().ok()?;
    (lux.is_finite() && lux >= 0.0).then_some(lux)
}

fn read_level(path: &Path) -> io::Result<u32> {
    fs::read_to_string(path)?.trim().parse().map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("cannot read {}: {error}", path.display()),
        )
    })
}

fn fade_backlight(device: &str, backlight: &Path, percent: u8) -> io::Result<bool> {
    let brightness = backlight.join("brightness");
    let start = read_level(&brightness)?;
    let max = read_level(&backlight.join("max_brightness"))?;
    let target = ((u64::from(max) * u64::from(percent) + 50) / 100) as u32;
    let mut previous = start;
    let started = Instant::now();

    while previous != target {
        thread::sleep(FADE_INTERVAL);
        // A brightness key can take over even while a fade is in progress.
        if read_level(&brightness)? != previous {
            return Ok(false);
        }

        let progress = (started.elapsed().as_secs_f64() / FADE_DURATION.as_secs_f64()).min(1.0);
        let eased = progress * progress * (3.0 - 2.0 * progress);
        let next = (f64::from(start) + (f64::from(target) - f64::from(start)) * eased).round() as u32;
        if next == previous {
            continue;
        }
        let status = Command::new("brightnessctl")
            .args(["-q", "-c", "backlight", "-d", device, "set"])
            .arg(next.to_string())
            .status()?;
        if !status.success() {
            return Err(io::Error::other(format!("brightnessctl failed: {status}")));
        }
        previous = next;
    }

    Ok(true)
}

fn adjust_backlight(
    device: &str,
    profile: &profiles::Profile,
    mut power_led: Option<PowerLed>,
    readings: Receiver<f64>,
) -> io::Result<()> {
    let backlight = Path::new("/sys/class/backlight").join(device);
    let mut last_target: Option<u8> = None;
    loop {
        let mut lux = readings
            .recv()
            .map_err(|_| io::Error::other("monitor-sensor stopped reporting light"))?;

        // Use the latest sample in a one-second window. The initial reading
        // can be a cached zero before the sensor takes its first measurement.
        let deadline = Instant::now() + Duration::from_secs(1);
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            match readings.recv_timeout(remaining) {
                Ok(sample) => lux = sample,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(io::Error::other("monitor-sensor stopped reporting light"));
                }
            }
        }

        let target = profile.target(lux);
        // Keep manual adjustments until ambient light changes enough to move
        // the automatic target by at least three percentage points.
        if last_target.is_some_and(|last| !profile.should_adjust(last, target)) {
            continue;
        }
        if fade_backlight(device, &backlight, target)? {
            println!("{lux} lux -> {target}% backlight");
            if let Some(Err(error)) = power_led.as_mut().map(|led| led.set_for_target(target)) {
                eprintln!("Power-button LED disabled for this session: {error}");
                power_led = None;
            }
        } else {
            println!("Backlight changed during fade to {target}%; keeping the new level");
        }
        last_target = Some(target);
    }
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let usage = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: sway-auto-brightness BACKLIGHT_DEVICE [--profile NAME] \
             [--power-led [--framework-tool ABSOLUTE_PATH]]",
        )
    };
    let device = args
        .next()
        .filter(|arg| !arg.starts_with('-'))
        .ok_or_else(usage)?;
    let mut profile = None;
    let mut enable_power_led = false;
    let mut framework_tool = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--profile" if profile.is_none() => {
                let name = args.next().ok_or_else(usage)?;
                profile = Some(profiles::Profile::named(&name).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, format!("unknown profile: {name}"))
                })?);
            }
            "--power-led" if !enable_power_led => enable_power_led = true,
            "--framework-tool" if framework_tool.is_none() => {
                let tool = args.next().ok_or_else(usage)?;
                if !Path::new(&tool).is_absolute() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "--framework-tool requires an absolute path",
                    ));
                }
                framework_tool = Some(tool);
            }
            _ => return Err(usage()),
        }
    }
    if framework_tool.is_some() && !enable_power_led {
        return Err(usage());
    }
    let power_led = if enable_power_led {
        if !PowerLed::supported() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "--power-led is only supported on the Framework Laptop 13 AMD Ryzen 7040",
            ));
        }
        Some(PowerLed {
            tool: framework_tool.unwrap_or_else(|| DEFAULT_FRAMEWORK_TOOL.to_owned()),
            last_level: None,
        })
    } else {
        None
    };
    let mut sensor = Command::new("stdbuf")
        .args(["-oL", "monitor-sensor", "--light"])
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = sensor.stdout.take().expect("monitor-sensor stdout pipe");
    let (sender, readings) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(lux) = lux_reading(&line) {
                if sender.send(lux).is_err() {
                    break;
                }
            }
        }
    });

    let result = adjust_backlight(&device, profile.unwrap_or(&profiles::DEFAULT), power_led, readings);
    let _ = sensor.kill();
    sensor.wait()?;
    result
}
