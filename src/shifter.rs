//! Optional, level-triggered H-pattern input. Only the game decides whether a shift is accepted.
use crate::{
    input::{InputDevice, InputEvent, InputState},
    virtual_controller::XboxButtons,
};
use serde::{Deserialize, Serialize};

pub const GATES: [&str; 8] = ["1", "2", "3", "4", "5", "6", "7", "R"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shifter {
    pub enabled: bool,
    pub device_id: String,
    pub device_name: String,
    pub uuid: [u8; 16],
    /// Native button codes, one per gear. Unused gates do not need bindings.
    pub gates: [Option<u32>; 8],
}
impl Shifter {
    pub fn matches(&self, d: &InputDevice) -> bool {
        d.id == self.device_id && d.name == self.device_name && d.uuid == self.uuid
    }
    pub fn bind(&mut self, index: usize, code: u32) -> Result<(), &'static str> {
        if index >= self.gates.len()
            || self
                .gates
                .iter()
                .enumerate()
                .any(|(i, c)| i != index && *c == Some(code))
        {
            return Err("Button already bound to another gear");
        }
        self.gates[index] = Some(code);
        Ok(())
    }
    pub fn valid(&self) -> bool {
        self.enabled
            && !self.device_id.is_empty()
            && self.gates.iter().any(Option::is_some)
            && self
                .gates
                .iter()
                .enumerate()
                .all(|(i, g)| g.is_none() || !self.gates[..i].contains(g))
    }
}
#[derive(Default)]
pub struct GateReader {
    armed: bool,
}
impl GateReader {
    pub fn update(
        &mut self,
        cfg: &Shifter,
        device: Option<&InputDevice>,
        state: &InputState,
        events: &[InputEvent],
        buttons: &mut XboxButtons,
    ) {
        if !cfg.valid() || !device.is_some_and(|d| cfg.matches(d)) {
            self.armed = false;
            return;
        }
        // Disconnect and reconnect may arrive together between two UI frames.
        let last_disconnect = events.iter().rposition(|e|matches!(e, InputEvent::DeviceDisconnected{device_id} if *device_id == cfg.device_id));
        if last_disconnect.is_some() {
            self.armed = false;
        }
        let mut held =
            cfg.gates.iter().enumerate().filter(|(_, c)| {
                c.is_some_and(|c| state.get_button(&cfg.device_id, c) == Some(true))
            });
        let first = held.next().map(|(i, _)| i);
        let multiple = held.next().is_some();
        // The backend is event driven: an empty initial cache does not prove neutral.
        // Require an observed release into neutral before accepting a gate after attachment.
        if !self.armed && first.is_none() {
            self.armed = events[last_disconnect.map_or(0, |i| i + 1)..]
                .iter()
                .any(|e| {
                    matches!(e,InputEvent::ButtonReleased{device_id,button_code,..}
                if *device_id==cfg.device_id && cfg.gates.contains(&Some(*button_code)))
                });
        }
        buttons.left_thumb = true;
        if self.armed && !multiple {
            match first {
                Some(0) => buttons.dpad_up = true,
                Some(1) => buttons.dpad_down = true,
                Some(2) => buttons.dpad_left = true,
                Some(3) => buttons.dpad_right = true,
                Some(4) => buttons.a = true,
                Some(5) => buttons.b = true,
                Some(6) => buttons.left_bumper = true,
                Some(7) => buttons.right_bumper = true,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::map_inputs,
        config::{AxisBinding, ButtonBinding, WheelConfig},
        virtual_controller::XboxControllerState,
    };
    use std::fmt::Write;

    fn device() -> InputDevice {
        InputDevice {
            id: "usb".into(),
            name: "Test wheel".into(),
            uuid: [42; 16],
            axes: vec![],
            buttons: vec![],
            has_force_feedback: false,
        }
    }
    fn profile() -> WheelConfig {
        let d = device();
        let axis = |code| AxisBinding {
            device_id: d.id.clone(),
            device_name: d.name.clone(),
            axis_code: code,
            min_value: 0.,
            max_value: 100.,
            inverted: false,
        };
        let btn = |code| ButtonBinding {
            device_id: d.id.clone(),
            device_name: d.name.clone(),
            button_code: code,
        };
        WheelConfig {
            steering: Some(axis(0)),
            clutch: Some(axis(1)),
            throttle: Some(axis(2)),
            brake: Some(axis(3)),
            shift_up: Some(btn(90)),
            shift_down: Some(btn(91)),
            shifter: Shifter {
                enabled: true,
                device_id: d.id,
                device_name: d.name,
                uuid: d.uuid,
                gates: std::array::from_fn(|i| Some(20 + i as u32)),
            },
            ..Default::default()
        }
    }
    fn labels(b: &XboxButtons) -> Vec<&'static str> {
        [
            (b.left_thumb, "ButtonL3"),
            (b.dpad_up, "DPadUp"),
            (b.dpad_down, "DPadDown"),
            (b.dpad_left, "DPadLeft"),
            (b.dpad_right, "DPadRight"),
            (b.a, "ButtonA"),
            (b.b, "ButtonB"),
            (b.left_bumper, "ButtonL1"),
            (b.right_bumper, "ButtonR1"),
            (b.y, "ButtonY"),
            (b.x, "ButtonX"),
        ]
        .into_iter()
        .filter_map(|(v, s)| v.then_some(s))
        .collect()
    }
    fn release(code: u32) -> InputEvent {
        InputEvent::ButtonReleased {
            device_id: "usb".into(),
            device_name: "Test wheel".into(),
            button_code: code,
        }
    }
    #[test]
    fn driver_to_game_trace() {
        let cfg = profile();
        let d = device();
        let mut reader = GateReader::default();
        let mut trace = String::new();
        let mut frame = |mode: &str,
                         presence: bool,
                         pressed: &[u32],
                         clutch: f32,
                         events: &[InputEvent],
                         want: &[&str],
                         gear: &str| {
            let mut state = InputState::default();
            state
                .buttons
                .insert(d.id.clone(), pressed.iter().map(|&c| (c, true)).collect());
            state.axes.insert(
                d.id.clone(),
                [(0, 75.), (1, clutch), (2, 50.), (3, 25.)].into(),
            );
            let out = map_inputs(&cfg, &state, &mut reader, presence.then_some(&d), events);
            let bits = labels(&out.buttons);
            assert_eq!(bits, want, "pressed={pressed:?}");
            assert_eq!(
                (out.left_stick_x, out.right_trigger, out.left_trigger),
                (0.5, 0.5, 0.25)
            );
            assert_eq!(out.left_stick_y, clutch / 50. - 1.);
            writeln!(
                &mut trace,
                "{mode}\t1\t1\t{}\t{}\t{gear}",
                if bits.is_empty() {
                    "-".into()
                } else {
                    bits.join(",")
                },
                out.left_stick_y
            )
            .unwrap();
        };
        let m = "ButtonL3";
        frame("h", true, &[], 0., &[], &[m], "0");
        frame("h", true, &[20], 0., &[], &[m], "0");
        frame("h", true, &[], 100., &[release(20)], &[m], "0");
        for (i, bit) in [
            "DPadUp",
            "DPadDown",
            "DPadLeft",
            "DPadRight",
            "ButtonA",
            "ButtonB",
            "ButtonL1",
            "ButtonR1",
        ]
        .iter()
        .enumerate()
        {
            let code = 20 + i as u32;
            let g = if i == 7 {
                "-1".into()
            } else {
                (i + 1).to_string()
            };
            frame("h", true, &[code], 50., &[], &[m, bit], &g);
            frame("h", true, &[code], 25., &[], &[m, bit], &g);
            frame("h", true, &[], 75., &[release(code)], &[m], "0");
        }
        frame("h", true, &[20, 21], 50., &[], &[m], "0");
        frame(
            "h",
            true,
            &[20, 90],
            50.,
            &[],
            &[m, "DPadUp", "ButtonY"],
            "1",
        );
        frame("h", false, &[20], 50., &[], &[], ".");
        frame("h", true, &[20], 50., &[], &[m], "0");
        frame("h", true, &[], 50., &[release(20)], &[m], "0");
        frame("h", true, &[27], 50., &[], &[m, "ButtonR1"], "-1");
        frame(
            "h",
            true,
            &[27],
            50.,
            &[InputEvent::DeviceDisconnected {
                device_id: d.id.clone(),
            }],
            &[m],
            "0",
        );
        frame("sequential", true, &[], 50., &[release(27)], &[m], ".");
        frame(
            "sequential",
            true,
            &[90, 23],
            50.,
            &[],
            &[m, "DPadRight", "ButtonY"],
            "up",
        );
        frame(
            "sequential",
            true,
            &[90, 23],
            50.,
            &[],
            &[m, "DPadRight", "ButtonY"],
            ".",
        );
        frame("sequential", true, &[], 50., &[], &[m], ".");
        frame("sequential", true, &[91], 50., &[], &[m, "ButtonX"], "down");
        if let Some(path) = std::env::var_os("ROWHEEL_SHIFTER_TRACE") {
            std::fs::write(path, trace).unwrap();
        }
    }
    #[test]
    fn profiles_fail_closed_and_preserve_legacy_inputs() {
        let mut cfg = profile();
        assert!(cfg.shifter.bind(0, 21).is_err());
        assert_eq!(cfg.shifter.gates[0], Some(20));
        cfg.shifter.gates[1] = Some(20);
        assert!(!cfg.shifter.valid());
        let mut state = InputState::default();
        state
            .buttons
            .insert("usb".into(), [(20, true), (90, true), (91, true)].into());
        cfg.clutch = None;
        let d = device();
        let check = |cfg: &WheelConfig, d: &InputDevice| {
            let XboxControllerState {
                buttons,
                left_stick_y,
                ..
            } = map_inputs(cfg, &state, &mut GateReader::default(), Some(d), &[]);
            assert_eq!(left_stick_y, 0.);
            assert_eq!(labels(&buttons), ["ButtonY", "ButtonX"]);
        };
        check(&cfg, &d);
        cfg.shifter = profile().shifter;
        cfg.shifter.enabled = false;
        check(&cfg, &d);
        cfg.shifter.enabled = true;
        let mut other = d.clone();
        other.uuid = [0; 16];
        check(&cfg, &other);
        assert!(serde_json::from_str::<WheelConfig>("{}")
            .unwrap()
            .shifter
            .gates
            .iter()
            .all(Option::is_none));
    }
}
