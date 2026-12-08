use crate::config::{AxisBinding, ButtonBinding, WheelConfig};
use crate::input::InputEvent;
use std::collections::HashMap;

const MIN_AXIS_MOVEMENT: f32 = 0.025;

#[derive(Debug, Clone, PartialEq)]
pub enum CalibrationStep {
    Welcome,
    SteeringLeft,
    SteeringRight,
    ThrottlePressed,
    ThrottleReleased,
    BrakePressed,
    BrakeReleased,
    ClutchPressed,
    ClutchReleased,
    ShiftUp,
    ShiftDown,
    Complete,
}

impl CalibrationStep {
    pub const TOTAL_STEPS: usize = 12;

    pub fn index(&self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::SteeringLeft => 1,
            Self::SteeringRight => 2,
            Self::ThrottlePressed => 3,
            Self::ThrottleReleased => 4,
            Self::BrakePressed => 5,
            Self::BrakeReleased => 6,
            Self::ClutchPressed => 7,
            Self::ClutchReleased => 8,
            Self::ShiftUp => 9,
            Self::ShiftDown => 10,
            Self::Complete => 11,
        }
    }

    pub fn instructions(&self) -> &'static str {
        match self {
            Self::Welcome => "Make sure your wheel and pedals are connected",
            Self::SteeringLeft => "Turn the steering wheel all the way to the LEFT, then continue",
            Self::SteeringRight => "Turn the steering wheel all the way to the RIGHT, then continue",
            Self::ThrottlePressed => "Press the THROTTLE pedal all the way down, then continue",
            Self::ThrottleReleased => "Release the THROTTLE pedal completely, then continue",
            Self::BrakePressed => "Press the BRAKE pedal all the way down, then continue",
            Self::BrakeReleased => "Release the BRAKE pedal completely, then continue",
            Self::ClutchPressed => "Press the CLUTCH pedal all the way down, then continue.\n(Or skip if you don't have a clutch)",
            Self::ClutchReleased => "Release the CLUTCH pedal completely, then continue",
            Self::ShiftUp => "Press the SHIFT UP button/paddle, then continue",
            Self::ShiftDown => "Press the SHIFT DOWN button/paddle, then continue",
            Self::Complete => "Successfully calibrated",
        }
    }

    pub fn can_skip(&self) -> bool {
        matches!(self, Self::ClutchPressed | Self::ClutchReleased)
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Welcome => Self::SteeringLeft,
            Self::SteeringLeft => Self::SteeringRight,
            Self::SteeringRight => Self::ThrottlePressed,
            Self::ThrottlePressed => Self::ThrottleReleased,
            Self::ThrottleReleased => Self::BrakePressed,
            Self::BrakePressed => Self::BrakeReleased,
            Self::BrakeReleased => Self::ClutchPressed,
            Self::ClutchPressed => Self::ClutchReleased,
            Self::ClutchReleased => Self::ShiftUp,
            Self::ShiftUp => Self::ShiftDown,
            Self::ShiftDown => Self::Complete,
            Self::Complete => Self::Complete,
        }
    }

    pub fn skip_clutch(&self) -> Self {
        if *self == Self::ClutchPressed || *self == Self::ClutchReleased {
            Self::ShiftUp
        } else {
            self.next()
        }
    }
}

// Tracker for axis movement
#[derive(Debug, Clone)]
struct AxisTracker {
    device_id: String,
    device_name: String,
    axis_code: u32,
    initial_value: f32,
    current_value: f32,
}

impl AxisTracker {
    fn movement(&self) -> f32 {
        (self.current_value - self.initial_value).abs()
    }
}

pub struct CalibrationWizard {
    pub step: CalibrationStep,
    pub config: WheelConfig,

    axis_trackers: HashMap<(String, u32), AxisTracker>,
    captured_axis: Option<(String, String, u32, f32)>, // device_id, device_name, axis_code, value

    captured_button: Option<(String, String, u32)>, // device_id, device_name, button_code
}

impl CalibrationWizard {
    pub fn new(existing_config: Option<WheelConfig>) -> Self {
        Self {
            step: CalibrationStep::Welcome,
            config: existing_config.unwrap_or_default(),
            axis_trackers: HashMap::new(),
            captured_axis: None,
            captured_button: None,
        }
    }

    pub fn process_event(&mut self, event: &InputEvent) {
        match event {
            InputEvent::AxisMoved { device_id, device_name, axis_code, value } => {
                if !value.is_finite() {
                    return;
                }
                let key = (device_id.clone(), *axis_code);

                if let Some(tracker) = self.axis_trackers.get_mut(&key) {
                    tracker.current_value = *value;
                } else {
                    self.axis_trackers.insert(key, AxisTracker {
                        device_id: device_id.clone(),
                        device_name: device_name.clone(),
                        axis_code: *axis_code,
                        initial_value: *value,
                        current_value: *value,
                    });
                }
            }
            InputEvent::ButtonPressed { device_id, device_name, button_code } => {
                self.captured_button = Some((
                    device_id.clone(),
                    device_name.clone(),
                    *button_code,
                ));
            }
            _ => {}
        }
    }

    fn second_endpoint_binding(&self) -> Option<&Option<AxisBinding>> {
        match self.step {
            CalibrationStep::SteeringRight => Some(&self.config.steering),
            CalibrationStep::ThrottleReleased => Some(&self.config.throttle),
            CalibrationStep::BrakeReleased => Some(&self.config.brake),
            CalibrationStep::ClutchReleased => Some(&self.config.clutch),
            _ => None,
        }
    }

    fn get_most_moved_axis(&self) -> Option<&AxisTracker> {
        // A second endpoint must belong to the same device and axis. Compare
        // against the recorded first endpoint, even if only one new event arrived.
        if let Some(binding) = self.second_endpoint_binding() {
            let binding = binding.as_ref()?;
            return self.axis_trackers.values().find(|axis| {
                axis.device_id == binding.device_id
                    && axis.axis_code == binding.axis_code
                    && (axis.current_value - binding.min_value).abs() > MIN_AXIS_MOVEMENT
            });
        }
        self.axis_trackers.values()
            .max_by(|a, b| a.movement().total_cmp(&b.movement()))
            .filter(|axis| axis.movement() > MIN_AXIS_MOVEMENT)
    }

    pub fn can_advance(&self) -> bool {
        !self.needs_axis_detection() || self.get_most_moved_axis().is_some()
    }

    pub fn capture_axis_position(&mut self) {
        self.captured_axis = self.get_most_moved_axis().map(|axis| (
            axis.device_id.clone(), axis.device_name.clone(), axis.axis_code, axis.current_value,
        ));
    }

    pub fn advance(&mut self) {
        self.capture_axis_position();
        if self.needs_axis_detection() && self.captured_axis.is_none() {
            return;
        }

        match self.step {
            CalibrationStep::SteeringLeft => {
                if let Some((device_id, device_name, axis_code, value)) = self.captured_axis.take() {
                    self.config.steering = Some(AxisBinding {
                        device_id,
                        device_name,
                        axis_code,
                        min_value: value,
                        max_value: value, // Will be updated in SteeringRight so not rn
                        inverted: false,
                    });
                }
            }
            CalibrationStep::SteeringRight => {
                if let (Some(ref mut steering), Some((_, _, _, value))) =
                    (&mut self.config.steering, self.captured_axis.take())
                {
                    steering.max_value = value;
                    // Inverted? (left should be less than right)
                    if steering.min_value > steering.max_value {
                        std::mem::swap(&mut steering.min_value, &mut steering.max_value);
                        steering.inverted = true;
                    }
                }
            }
            CalibrationStep::ThrottlePressed => {
                if let Some((device_id, device_name, axis_code, value)) = self.captured_axis.take() {
                    self.config.throttle = Some(AxisBinding {
                        device_id,
                        device_name,
                        axis_code,
                        min_value: value, // Will be swapped if needed
                        max_value: value,
                        inverted: false,
                    });
                }
            }
            CalibrationStep::ThrottleReleased => {
                if let (Some(ref mut throttle), Some((_, _, _, value))) =
                    (&mut self.config.throttle, self.captured_axis.take())
                {
                    let pressed_value = throttle.max_value;
                    throttle.min_value = value;
                    throttle.max_value = pressed_value;

                    if throttle.min_value > throttle.max_value {
                        std::mem::swap(&mut throttle.min_value, &mut throttle.max_value);
                        throttle.inverted = true;
                    }
                }
            }
            CalibrationStep::BrakePressed => {
                if let Some((device_id, device_name, axis_code, value)) = self.captured_axis.take() {
                    self.config.brake = Some(AxisBinding {
                        device_id,
                        device_name,
                        axis_code,
                        min_value: value,
                        max_value: value,
                        inverted: false,
                    });
                }
            }
            CalibrationStep::BrakeReleased => {
                if let (Some(ref mut brake), Some((_, _, _, value))) =
                    (&mut self.config.brake, self.captured_axis.take())
                {
                    let pressed_value = brake.max_value;
                    brake.min_value = value;
                    brake.max_value = pressed_value;

                    if brake.min_value > brake.max_value {
                        std::mem::swap(&mut brake.min_value, &mut brake.max_value);
                        brake.inverted = true;
                    }
                }
            }
            CalibrationStep::ClutchPressed => {
                if let Some((device_id, device_name, axis_code, value)) = self.captured_axis.take() {
                    self.config.clutch = Some(AxisBinding {
                        device_id,
                        device_name,
                        axis_code,
                        min_value: value,
                        max_value: value,
                        inverted: false,
                    });
                }
            }
            CalibrationStep::ClutchReleased => {
                if let (Some(ref mut clutch), Some((_, _, _, value))) =
                    (&mut self.config.clutch, self.captured_axis.take())
                {
                    let pressed_value = clutch.max_value;
                    clutch.min_value = value;
                    clutch.max_value = pressed_value;

                    if clutch.min_value > clutch.max_value {
                        std::mem::swap(&mut clutch.min_value, &mut clutch.max_value);
                        clutch.inverted = true;
                    }
                }
            }
            CalibrationStep::ShiftUp => {
                if let Some((device_id, device_name, button_code)) = self.captured_button.take() {
                    self.config.shift_up = Some(ButtonBinding {
                        device_id,
                        device_name,
                        button_code,
                    });
                }
            }
            CalibrationStep::ShiftDown => {
                if let Some((device_id, device_name, button_code)) = self.captured_button.take() {
                    self.config.shift_down = Some(ButtonBinding {
                        device_id,
                        device_name,
                        button_code,
                    });
                }
            }
            CalibrationStep::Complete => {
                if let Err(e) = self.config.save() {
                    log::error!("Failed to save config: {}", e);
                }
            }
            _ => {}
        }

        // Reset all the trackers for next step
        self.axis_trackers.clear();
        self.captured_axis = None;
        self.captured_button = None;

        self.step = self.step.next();
    }

    pub fn skip(&mut self) {
        if !self.step.can_skip() {
            return;
        }
        self.config.clutch = None;
        self.axis_trackers.clear();
        self.captured_axis = None;
        self.captured_button = None;

        self.step = self.step.skip_clutch();
    }

    /// Get info about the detected axis for ui
    pub fn get_detected_axis_info(&self) -> Option<String> {
        self.get_most_moved_axis().map(|tracker| {
            let movement = self.second_endpoint_binding()
                .and_then(Option::as_ref)
                .map(|binding| (tracker.current_value - binding.min_value).abs())
                .unwrap_or_else(|| tracker.movement());
            format!(
                "{} - Axis {} (movement: {:.4})",
                tracker.device_name,
                tracker.axis_code,
                movement
            )
        })
    }

    /// Get info about the detected button for ui
    pub fn get_detected_button_info(&self) -> Option<String> {
        self.captured_button.as_ref().map(|(_, name, code)| {
            format!("{} - Button {}", name, code)
        })
    }

    /// Are we in a step that needs axis detection?
    pub fn needs_axis_detection(&self) -> bool {
        matches!(
            self.step,
            CalibrationStep::SteeringLeft
                | CalibrationStep::SteeringRight
                | CalibrationStep::ThrottlePressed
                | CalibrationStep::ThrottleReleased
                | CalibrationStep::BrakePressed
                | CalibrationStep::BrakeReleased
                | CalibrationStep::ClutchPressed
                | CalibrationStep::ClutchReleased
        )
    }

    /// Are we in a step that needs button detection?
    pub fn needs_button_detection(&self) -> bool {
        matches!(
            self.step,
            CalibrationStep::ShiftUp | CalibrationStep::ShiftDown
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(wizard: &mut CalibrationWizard, id: &str, code: u32, value: f32) {
        wizard.process_event(&InputEvent::AxisMoved {
            device_id: id.into(),
            device_name: id.into(),
            axis_code: code,
            value,
        });
    }

    fn steer_left(wizard: &mut CalibrationWizard, value: f32) {
        wizard.advance(); // Welcome.
        axis(wizard, "wheel", 7, 0.0);
        axis(wizard, "wheel", 7, value);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::SteeringRight);
    }

    #[test]
    fn no_input_cannot_finish_a_required_step() {
        let mut wizard = CalibrationWizard::new(None);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::SteeringLeft);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::SteeringLeft);
        axis(&mut wizard, "wheel", 7, f32::NAN);
        axis(&mut wizard, "pedals", 9, f32::INFINITY);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::SteeringLeft);
        assert!(wizard.config.steering.is_none());
    }

    #[test]
    fn second_endpoint_cannot_come_from_another_axis_or_device() {
        let mut wizard = CalibrationWizard::new(None);
        steer_left(&mut wizard, -0.8);
        axis(&mut wizard, "pedals", 7, -1.0);
        axis(&mut wizard, "pedals", 7, 1.0);
        axis(&mut wizard, "wheel", 9, -1.0);
        axis(&mut wizard, "wheel", 9, 1.0);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::SteeringRight);
        axis(&mut wizard, "wheel", 7, -0.799);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::SteeringRight);
        axis(&mut wizard, "wheel", 7, 0.7);
        wizard.advance();
        let binding = wizard.config.steering.as_ref().unwrap();
        assert_eq!(wizard.step, CalibrationStep::ThrottlePressed);
        assert_eq!((binding.device_id.as_str(), binding.axis_code), ("wheel", 7));
        assert_eq!(binding.normalize(-0.8), -1.0);
        assert_eq!(binding.normalize(0.7), 1.0);
    }

    #[test]
    fn one_opposite_endpoint_event_is_enough_for_an_inverted_wheel() {
        let mut wizard = CalibrationWizard::new(None);
        steer_left(&mut wizard, 0.75);
        axis(&mut wizard, "wheel", 7, -0.9);
        wizard.advance();
        let binding = wizard.config.steering.as_ref().unwrap();
        assert!(binding.inverted);
        assert_eq!(binding.normalize(0.75), -1.0);
        assert_eq!(binding.normalize(-0.9), 1.0);
    }

    #[test]
    fn separate_pedals_and_inverted_trigger_ranges_still_work() {
        let mut wizard = CalibrationWizard::new(None);
        steer_left(&mut wizard, -0.75);
        axis(&mut wizard, "wheel", 7, 0.75);
        wizard.advance();
        axis(&mut wizard, "pedal-set", 12, 1.0);
        axis(&mut wizard, "pedal-set", 12, -1.0);
        wizard.advance();
        axis(&mut wizard, "pedal-set", 12, 1.0);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::BrakePressed);
        axis(&mut wizard, "pedal-set", 13, -0.85);
        axis(&mut wizard, "pedal-set", 13, 0.9);
        wizard.advance();
        axis(&mut wizard, "pedal-set", 13, -0.85);
        wizard.advance();
        assert_eq!(wizard.step, CalibrationStep::ClutchPressed);
        let throttle = wizard.config.throttle.as_ref().unwrap();
        let brake = wizard.config.brake.as_ref().unwrap();
        assert_eq!(throttle.device_id, "pedal-set");
        assert_eq!(throttle.normalize_trigger(-1.0), 1.0);
        assert_eq!(throttle.normalize_trigger(1.0), 0.0);
        assert_eq!(brake.normalize_trigger(0.9), 1.0);
        assert_eq!(brake.normalize_trigger(-0.85), 0.0);
    }

    #[test]
    fn skipping_a_partially_bound_clutch_does_not_keep_it() {
        let mut wizard = CalibrationWizard::new(None);
        wizard.step = CalibrationStep::ClutchPressed;
        axis(&mut wizard, "pedal-set", 14, -0.9);
        axis(&mut wizard, "pedal-set", 14, 0.9);
        wizard.advance();
        assert!(wizard.config.clutch.is_some());
        wizard.skip();
        assert_eq!(wizard.step, CalibrationStep::ShiftUp);
        assert!(wizard.config.clutch.is_none());
    }

    #[test]
    fn saved_zero_range_binding_is_incomplete() {
        let axis = AxisBinding {
            device_id: "d".into(),
            device_name: "d".into(),
            axis_code: 0,
            min_value: -1.0,
            max_value: 1.0,
            inverted: false,
        };
        let paddle = ButtonBinding {
            device_id: "d".into(),
            device_name: "d".into(),
            button_code: 0,
        };
        let mut config = WheelConfig {
            steering: Some(axis.clone()),
            throttle: Some(axis.clone()),
            brake: Some(axis),
            shift_up: Some(paddle.clone()),
            shift_down: Some(paddle),
            ..Default::default()
        };
        assert!(config.is_complete());
        config.steering.as_mut().unwrap().max_value = -1.0;
        assert!(!config.is_complete());
    }
}
