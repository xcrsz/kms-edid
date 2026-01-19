# kms-edid

`kms-edid` is a console-first EDID inspection and override tool for **FreeBSD and GhostBSD**.

It reads EDID data directly from the **DRM KMS connector EDID blob**, without using X11 or Wayland. This makes it usable from a text console, over SSH, or in recovery scenarios where the desktop stack does not start.

The tool can also install a captured EDID into `/boot/modules/edid` and update `/boot/loader.conf` so the kernel DRM stack uses a known good EDID at boot.

## Why this exists

Many TVs expose incomplete or non-standard EDID data over HDMI.  
FreeBSD and GhostBSD tend to trust EDID strictly, which can result in:

- No signal on HDMI
- Black screen during boot
- KMS failing to attach
- Desktop environments not starting

Other systems often appear to “just work” because they ignore EDID and fall back to conservative modes.

`kms-edid` provides a **controlled and auditable workaround**:
- Inspect the EDID the kernel actually sees
- Capture it to disk
- Force that EDID at boot if needed

This is also useful for preparing high quality bug reports for graphics maintainers.

## Key features

- No X11 or Wayland dependency
- Reads EDID directly from DRM KMS
- Lists connectors and connection state
- Dumps raw EDID to `.bin` files
- Prints a small human-readable EDID summary
- Installs EDID into `/boot/modules/edid`
- Safely edits `/boot/loader.conf` with backups
- Fully reversible

No YAML. No background daemons. One small CLI.

## Requirements

- FreeBSD or GhostBSD
- DRM KMS enabled
- libdrm runtime and headers installed
- Access to `/dev/dri/card*` (root or appropriate permissions)

### Important note about `/dev/dri`

If `/dev/dri/card0` does not exist, this tool cannot work.

That means DRM KMS is not loaded.

Typical fixes:

Intel:
```sh
sudo kldload i915kms
sudo sysrc kld_list+="i915kms"
````

AMD:

```sh
sudo kldload amdgpu
sudo sysrc kld_list+="amdgpu"
```

Then reboot.

You can confirm with:

```sh
ls -la /dev/dri
```

## Building

You need `libdrm` installed.

```sh
sudo pkg install libdrm
```

Build:

```sh
cargo build --release
```

If your system uses `/usr/local/include` and `/usr/local/lib`, the build may need:

```sh
env CFLAGS="-I/usr/local/include -I/usr/local/include/libdrm" \
    RUSTFLAGS="-C link-arg=-L/usr/local/lib" \
    cargo build --release
```

## Usage

### List connectors

```sh
kms-edid list
```

If EDID is not visible as a regular user, run as root:

```sh
sudo kms-edid list
```

Example output:

```
HDMI-A-1     connected     edid:yes   modes:12
eDP-1        connected     edid:yes   modes:18
DP-1         disconnected  edid:no    modes:0
```

### Show EDID summary

```sh
sudo kms-edid report --all
```

Or for a specific connector:

```sh
sudo kms-edid report --output HDMI-A-1
```

### Dump EDID

Automatically choose the best connector:

```sh
sudo kms-edid dump --auto
```

Dump all connected outputs:

```sh
sudo kms-edid dump --all --dir /tmp/edid
```

### Apply EDID override (persistent)

Automatically choose connector:

```sh
sudo kms-edid apply --auto
sudo reboot
```

Or explicitly:

```sh
sudo kms-edid apply --output HDMI-A-1
sudo reboot
```

This will:

* Copy the EDID to `/boot/modules/edid/HDMI-A-1.bin`
* Add one line to `/boot/loader.conf`

Example line:

```
drm_kms_helper.edid_firmware=HDMI-A-1:edid/HDMI-A-1.bin
```

A timestamped backup of `loader.conf` is created automatically.

### Revert changes

```sh
sudo kms-edid revert
sudo reboot
```

This removes the line added by `kms-edid` but keeps backups.

## Common troubleshooting

### `/dev/dri/card0` missing

DRM KMS is not loaded. Load the correct GPU module and reboot.

### `edid:no` for a connected HDMI display

Often happens with TVs. Try forcing a safe framebuffer mode first:

In `/boot/loader.conf`:

```
kern.vt.fb.default_mode="1024x768"
```

Reboot, then retry `kms-edid`.

### Tool works only as root

This is normal on many systems. DRM device nodes often require root.

## Design notes

* Uses libdrm directly
* No bindgen; a tiny C shim exposes constants safely
* Conservative parsing of EDID
* Designed for recovery and debugging first, convenience second

## License

BSD 2-Clause License.

Copyright © 2026
Vester Thacker


