# Sway auto-brightness

Adjust your laptop panel's backlight using an IIO ambient-light sensor. The
brightness eases toward its target over 750 ms. A manual brightness adjustment
interrupts an active fade and holds until the light changes enough to move the
automatic target by at least three percentage points.

**Vibe-coded disclaimer:** This project was vibe-coded with AI assistance and is
provided as-is. Tested on a Framework Laptop 13 Pro running NixOS and Sway.

## Run

Install Rust, GNU coreutils (`stdbuf`), `brightnessctl`, and `iio-sensor-proxy`
(`monitor-sensor`). Ensure `monitor-sensor --light` reports readings in lux and
your Sway session has permission to set the panel brightness with
`brightnessctl`.

List available backlight devices, then build and run with the device name for
your internal panel.

```sh
brightnessctl --list --class=backlight
cargo build --release
./target/release/sway-auto-brightness intel_backlight
```

To start it with Sway, place the binary somewhere on your session's `PATH`
and add this line to your Sway config, using your device name.

```text
exec sway-auto-brightness intel_backlight
```

## Framework Laptop 13 AMD Ryzen 7040 (non-Pro)

This model is detected automatically. Its panel uses about 47% at 25 lux
(the measured indoor light level) and reaches 100% around 3,000 lux. The
Framework Laptop 13 Pro and other models keep the original curve.

### Optional fingerprint / power-button LED

On the AMD 7040, the white ring around the fingerprint reader is the power
LED. Its `/sys/class/leds/chromeos:white:power/brightness` interface can switch
it on or off, but the firmware does not honor intermediate values there.
The service instead sets the firmware's **low**, **medium**, or **high**
setting as the screen brightens, without taking over the power LED trigger.
This changes the firmware's selected level; it remains set after the service
stops and can be changed again in BIOS.

Install [Framework's `framework_tool`](https://github.com/FrameworkComputer/framework-system)
at `/usr/bin/framework_tool` (`framework-system` on Arch). With
`sudo visudo -f /etc/sudoers.d/sway-auto-brightness`, grant your login only
these exact commands (replace `YOUR_USERNAME`):

```sudoers
YOUR_USERNAME ALL=(root) NOPASSWD: /usr/bin/framework_tool --driver cros-ec --fp-led-level low, /usr/bin/framework_tool --driver cros-ec --fp-led-level medium, /usr/bin/framework_tool --driver cros-ec --fp-led-level high
```

Then add `--power-led` to the Sway startup command:

```text
exec sway-auto-brightness amdgpu_bl1 --power-led
```

## License

[WTFPL v2](LICENSE).
