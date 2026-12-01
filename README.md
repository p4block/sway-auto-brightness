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

## License

[WTFPL v2](LICENSE).
