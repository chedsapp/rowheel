# RoWheel

A crossplatform (Linux + Windows) Rust application for racing wheel + force feedback support in Roblox

After calibrating your wheel, Rowheel emulates a gamepad recognizeable by Roblox and mirrors your inputs. Haptic effects uploaded to the controller by Roblox are then processed and sent to your racing wheel's force feedback enabled axis.

This should theoretically work with any wheel.

<img width="503" height="442" alt="image" src="https://github.com/user-attachments/assets/b2a4a2e4-8b18-4a5f-a549-1f600b370448" /> <img width="490" height="442" alt="image" src="https://github.com/user-attachments/assets/d5cd6f5c-4c97-45c0-8bfa-31869f3c93a2" />

## Installation (Arch & friends)

Install the [rowheel](https://aur.archlinux.org/packages/rowheel)<sup>AUR</sup> package with your preferred AUR helper.

<sup>(maintained by [chedsapp](https://aur.archlinux.org/account/chedsapp))</sup>

## Building

### Prerequisites

Both platforms require the [Rust toolchain](https://rustup.rs/).

### Linux

Install the required development libraries:

```bash
# Debian/Ubuntu
sudo apt install libudev-dev

# Fedora
sudo dnf install systemd-devel

# Arch Linux
sudo pacman -S systemd-libs
```

Build and run:

```bash
cargo build --release
./target/release/rowheel
```

### Windows

1. Install the [ViGEm Bus Driver](https://github.com/nefarius/ViGEmBus/releases) (required for virtual gamepad emulation)

2. Build and run:

```powershell
cargo build --release
.\target\release\rowheel.exe
```

## Notice
* Optional H-pattern support requires a driving experience that reads absolute gear inputs.
* For Linux users, Roblox controller haptic support has been historically hit-or-miss. Driving should work just fine, but as of **1/14/26**, rumble updates don't seem to upload to the connected gamepad correctly - so force feedback effects currently aren't felt. *(This problem only affects Sober. When tested in Roblox Studio via Wine/Vinegar it works just fine.)*

## Optional H-pattern input

Finish normal calibration (leave shift steps unbound if you have no paddles). Open **H-pattern shifter (optional)**, enable it, and select the physical wheel or USB shifter, not the emulated Xbox pad. Click a gear, engage that gate, then return to neutral. Repeat for the installed gates and save. After startup or reconnect, engage a bound gear and return to neutral once before driving. If the device slot changes, reselect and rebind. Unused gates can be left empty.

For games: the marker is held L3. With that marker present, gears 1–7 and reverse use D-pad up/down/left/right, A, B, LB and RB respectively. No bit or conflicting gates means neutral; no marker means no H input. Read held state from one selected gamepad. Opt in only while driving, reserve these buttons then restore ordinary camera/menu input when finished. Sequential mode continues to use Y/X up/down. The game decides whether a shift is accepted. A calibrated clutch still gets the full signed left-stick-Y axis; without a pedal the stock transport sends zero (indistinguishable from mid-travel), so provide an explicit clutch-assist setting if needed.

This supports button-per-gate shifters, independent digital sequential levers and paddles. Analog X/Y-only shifters, pulse-only absolute gates and truck range/splitter selectors need dedicated mappings and are not covered. No physical hardware or Sober haptics claim is made by the simulated tests.
