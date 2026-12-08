# Opt-in RoWheel shifter game receiver

This is an integration sample, not an installable driver. The host game must explicitly select driving mode, the RoWheel virtual gamepad slot and an input mode. Profiles are not auto-detected. Other games and physical button layouts are not automatically supported.

Copy Receiver.luau, TransmissionExample.luau (optional) and RobloxAdapter.luau to sibling ModuleScripts under those names. Create a receiver once when the user enters driving mode; dispose and recreate on mode/slot changes. Example:

    local poll, close = require(adapter)(Enum.UserInputType.Gamepad2, "h", {released=-1, pressed=1})
    -- In the game's existing input update:
    local snapshot = poll()
    gear = shiftExample(gear, snapshot, speedMetresPerSecond)
    -- On exit: disconnect input update and call close().

The UI's explicit wheel plus shifter selection must establish the correct slot. Poll coherent button snapshots; do not process each button's rising edge as the final gate. Gate travel can look like neutral in an individual poll. A whole transient occurring between polls can be missed. The adapter samples current state, not an event history.

* H: ButtonL3 must be held. Gate bits 1/2/3/4 = DPadUp/Down/Left/Right, 5/6/7/reverse = ButtonA/B/L1/R1. Marked report with no gate is neutral. Multiple bits are invalid. On startup, disconnect, lost marker or raw invalid input, the receiver waits for a valid observed neutral before it can engage a gear. One request per state transition. The encoder may already map contradictory physical gates to neutral before they reach the receiver; neutral can disengage, never engages a new forward or reverse gear by itself.
* Sequential: Y is up, X down; paddles and sequential levers report identically **when explicitly mapped to those same buttons**. Requires release before first action, after a conflicting press, and between repeated shifts. Automatic mode ignores these inputs. No shifter physics is imposed by the transport.
* Analog clutch: configure measured released/pressed endpoints; or omit clutch configuration to disable. Windows outgoing signed axis uses -1 released, +1 pressed. Verify actual Thumbstick1.Y polarity and full travel in Studio before shipping; a centered axis does not prove a pedal exists. Mock H policy accepts >75% clutch and blocks reverse above 1 m/s; rejected engagements require returning through neutral/reselecting. A game may adopt another policy. Called sample code preserves current gear on disconnect; games can choose their safe behavior.
* In driving context, explicitly consume reserved gear buttons in the game's input router for the selected slot. Preserve menu/back/other controllers and restore normal bindings upon exit. The sample does **not** globally bind/sink buttons or alter Roblox system UI.
* Tests: if you have an official Luau CLI, run `luau test.luau`; fallback `texlua run.lua`. Optional `texlua run.lua trace.tsv` consumes actual mapped Rust fixtures: mode, slot, connected(0/1), comma-joined Roblox buttons, signed clutch, expected gear/edge or dot. Simulated state is not a run of Roblox, ViGEm, Wine/Sober or a USB wheel.

From the repository root, run the Rust mapper tests (including the trace producer)
with `ROWHEEL_SHIFTER_TRACE=/tmp/rowheel-shifter.tsv cargo test shifter::tests`
(on PowerShell set `$env:ROWHEEL_SHIFTER_TRACE` first). Compare with the checked-in
`rust-trace.tsv` or pass the generated TSV to `texlua run.lua /tmp/rowheel-shifter.tsv` from this example directory.
