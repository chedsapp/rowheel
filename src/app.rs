use crate::calibration::{CalibrationStep, CalibrationWizard};
use crate::config::WheelConfig;
use crate::force_feedback::{ForceFeedback, ForceFeedbackDevice};
use crate::input::InputReader;
use crate::virtual_controller::{VirtualController, VirtualXboxController, XboxControllerState};
use eframe::egui;

#[derive(Debug, Clone, PartialEq)]
pub enum AppMode {
    Calibrating,
    Running,
}

pub struct RoWheelApp {
    mode: AppMode,
    config: Option<WheelConfig>,
    input_reader: Option<InputReader>,
    virtual_controller: Option<Box<dyn VirtualController>>,
    force_feedback: Option<Box<dyn ForceFeedback>>,
    calibration: Option<CalibrationWizard>,

    detected_input_info: String,
    status_message: String,
    show_debug: bool,

    gate_reader: crate::shifter::GateReader,
    bind_gate: Option<usize>,
    current_state: XboxControllerState,
}

pub(crate) fn map_inputs(config:&WheelConfig, state:&crate::input::InputState, gate_reader:&mut crate::shifter::GateReader,
    gate_device:Option<&crate::input::InputDevice>, events:&[crate::input::InputEvent]) -> XboxControllerState {
    let mut xbox_state = XboxControllerState::default();

    if let Some(ref steering) = config.steering {
        if let Some(value) = state.get_axis(&steering.device_id, steering.axis_code) {
            xbox_state.left_stick_x = steering.normalize(value);
        }
    }

    if let Some(ref clutch) = config.clutch {
        if let Some(value) = state.get_axis(&clutch.device_id, clutch.axis_code) {
            xbox_state.left_stick_y = clutch.normalize(value);
        }
    }

    if let Some(ref throttle) = config.throttle {
        if let Some(value) = state.get_axis(&throttle.device_id, throttle.axis_code) {
            xbox_state.right_trigger = throttle.normalize_trigger(value);
        }
    }

    if let Some(ref brake) = config.brake {
        if let Some(value) = state.get_axis(&brake.device_id, brake.axis_code) {
            xbox_state.left_trigger = brake.normalize_trigger(value);
        }
    }

    if let Some(ref shift_up) = config.shift_up {
        if let Some(pressed) = state.get_button(&shift_up.device_id, shift_up.button_code) {
            xbox_state.buttons.y = pressed;
        }
    }

    if let Some(ref shift_down) = config.shift_down {
        if let Some(pressed) = state.get_button(&shift_down.device_id, shift_down.button_code) {
            xbox_state.buttons.x = pressed;
        }
    }

    gate_reader.update(&config.shifter, gate_device, state, events, &mut xbox_state.buttons);
    xbox_state
}

impl RoWheelApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let fonts = egui::FontDefinitions::default();
        cc.egui_ctx.set_fonts(fonts);

        let config = WheelConfig::load();
        let has_config = config.as_ref().map(|c| c.is_complete()).unwrap_or(false);

        let input_reader = match InputReader::new() {
            Ok(reader) => Some(reader),
            Err(e) => {
                log::error!("Failed to initialize input reader: {}", e);
                None
            }
        };

        let mode = if has_config {
            AppMode::Running
        } else {
            AppMode::Calibrating
        };

        let calibration = if mode == AppMode::Calibrating {
            Some(CalibrationWizard::new(config.clone()))
        } else {
            None
        };

        let virtual_controller: Option<Box<dyn VirtualController>> = if mode == AppMode::Running {
            match VirtualXboxController::new() {
                Ok(vc) => Some(Box::new(vc)),
                Err(e) => {
                    log::error!("Failed to create virtual controller: {}", e);
                    None
                }
            }
        } else {
            None
        };

        Self {
            mode,
            config,
            input_reader,
            virtual_controller,
            force_feedback: None,
            calibration,
            detected_input_info: String::new(),
            status_message: String::new(),
            show_debug: false,
            gate_reader: Default::default(),
            bind_gate: None,
            current_state: XboxControllerState::default(),
        }
    }

    fn start_calibration(&mut self) {
        self.gate_reader = Default::default();
        self.bind_gate = None;
        self.mode = AppMode::Calibrating;
        self.calibration = Some(CalibrationWizard::new(self.config.clone()));
        self.virtual_controller = None;
    }

    fn finish_calibration(&mut self) {
        if let Some(ref calibration) = self.calibration {
            self.config = Some(calibration.config.clone());

            match VirtualXboxController::new() {
                Ok(vc) => {
                    self.virtual_controller = Some(Box::new(vc));
                    self.status_message = "Gamepad connected".to_string();
                }
                Err(e) => {
                    self.status_message = format!("Failed to create gamepad: {}", e);
                    log::error!("{}", self.status_message);
                }
            }

            match ForceFeedbackDevice::new(None) {
                Ok(ff) => {
                    if ff.is_available() {
                        self.force_feedback = Some(Box::new(ff));
                        log::info!("Force feedback initialized");
                    }
                }
                Err(e) => {
                    log::warn!("Force feedback not available: {}", e);
                }
            }
        }

        self.calibration = None;
        self.mode = AppMode::Running;
    }

    fn process_inputs(&mut self) {
        let Some(ref mut reader) = self.input_reader else {
            return;
        };

        let events = reader.poll();

        if let Some(ref mut calibration) = self.calibration {
            for event in &events {
                calibration.process_event(event);
            }

            if calibration.needs_axis_detection() {
                self.detected_input_info = calibration
                    .get_detected_axis_info()
                    .unwrap_or_else(|| "Move an input...".to_string());
            } else if calibration.needs_button_detection() {
                self.detected_input_info = calibration
                    .get_detected_button_info()
                    .unwrap_or_else(|| "Press a button...".to_string());
            }
        }

        if self.mode == AppMode::Running {
            if let (Some(i), Some(config)) = (self.bind_gate, self.config.as_mut()) {
                for event in &events {
                    if let crate::input::InputEvent::ButtonPressed {device_id,button_code,..} = event {
                        if reader.devices().get(device_id).is_some_and(|d|config.shifter.matches(d)) {
                            self.status_message=match config.shifter.bind(i,*button_code) {
                                Ok(()) => { self.bind_gate=None; String::from("Gear bound. Return the lever to neutral.") },
                                Err(e) => e.to_owned(),
                            };
                            break;
                        }
                    }
                }
            }
            if let Some(ref config) = self.config {
                let state = reader.state();

                let gate_device = reader.devices().get(&config.shifter.device_id).filter(|_| self.bind_gate.is_none());
                let xbox_state=map_inputs(config,state,&mut self.gate_reader,gate_device,&events);
                self.current_state = xbox_state.clone();

                if let Some(ref mut vc) = self.virtual_controller {
                    if let Err(e) = vc.update(&xbox_state) {
                        log::error!("Failed to update virtual controller: {}", e);
                    }

                    if let Ok(rumble) = vc.get_rumble() {
                        if rumble.large_motor > 0.01 || rumble.small_motor > 0.01 {
                            log::info!("Rumble from game: large={:.2}, small={:.2}",
                                       rumble.large_motor, rumble.small_motor);
                        }
                        if let Some(ref mut ff) = self.force_feedback {
                            if let Err(e) = ff.apply_rumble(&rumble) {
                                log::error!("Failed to apply force feedback: {}", e);
                            }
                        }
                    }
                }
            }
        }
    }

    fn render_calibration_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.heading("RoWheel Calibration");
                ui.add_space(30.0);

                if let Some(ref calibration) = self.calibration {
                    let progress = calibration.step.index() as f32 / CalibrationStep::TOTAL_STEPS as f32;

                    ui.add(egui::ProgressBar::new(progress).show_percentage());
                    ui.add_space(20.0);

                    let step_name = match calibration.step {
                        CalibrationStep::Welcome => "Welcome",
                        CalibrationStep::SteeringLeft | CalibrationStep::SteeringRight => "Steering",
                        CalibrationStep::ThrottlePressed | CalibrationStep::ThrottleReleased => "Throttle",
                        CalibrationStep::BrakePressed | CalibrationStep::BrakeReleased => "Brake",
                        CalibrationStep::ClutchPressed | CalibrationStep::ClutchReleased => "Clutch",
                        CalibrationStep::ShiftUp => "Shift Up",
                        CalibrationStep::ShiftDown => "Shift Down",
                        CalibrationStep::Complete => "Complete",
                    };
                    ui.label(egui::RichText::new(step_name).size(24.0).strong());
                    ui.add_space(15.0);

                    ui.label(egui::RichText::new(calibration.step.instructions()).size(16.0));
                    ui.add_space(20.0);

                    if calibration.needs_axis_detection() || calibration.needs_button_detection() {
                        ui.group(|ui| {
                            ui.label("Detected:");
                            ui.label(egui::RichText::new(&self.detected_input_info).monospace());
                        });
                        ui.add_space(20.0);
                    }
                }

                let (is_complete, can_skip) = self.calibration
                    .as_ref()
                    .map(|c| (c.step == CalibrationStep::Complete, c.step.can_skip()))
                    .unwrap_or((false, false));

                ui.horizontal(|ui| {
                    if is_complete {
                        if ui.button(egui::RichText::new("Start").size(18.0)).clicked() {
                            self.finish_calibration();
                        }
                    } else if self.calibration.is_some() {
                        if ui.button(egui::RichText::new("Next").size(18.0)).clicked() {
                            if let Some(ref mut cal) = self.calibration {
                                cal.advance();
                            }
                        }

                        if can_skip {
                            if ui.button(egui::RichText::new("Skip").size(18.0)).clicked() {
                                if let Some(ref mut cal) = self.calibration {
                                    cal.skip();
                                }
                            }
                        }
                    }
                });
            });
        });
    }

    fn render_running_ui(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("RoWheel");
                ui.separator();
                if ui.button("Recalibrate").clicked() {
                    self.start_calibration();
                }
                ui.separator();
                ui.checkbox(&mut self.show_debug, "Debug");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status = if self.virtual_controller.as_ref().map(|vc| vc.is_connected()).unwrap_or(false) {
                        egui::RichText::new("Connected").color(egui::Color32::GREEN)
                    } else {
                        egui::RichText::new("Disconnected").color(egui::Color32::RED)
                    };
                    ui.label(status);
                });
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if !self.status_message.is_empty() {
                ui.label(&self.status_message);
                ui.add_space(10.0);
            }

            ui.collapsing("H-pattern shifter (optional)", |ui| {
                let (Some(cfg), Some(reader))=(self.config.as_mut(),self.input_reader.as_ref()) else {return};
                let sh=&mut cfg.shifter;
                if ui.checkbox(&mut sh.enabled,"Enable absolute gear output").changed() {
                    self.gate_reader=Default::default(); self.bind_gate=None;
                }
                if sh.enabled {
                    ui.label("Choose the physical shifter, not the emulated controller. After connecting, engage a gear and return to neutral once.");
                    egui::ComboBox::from_label("Physical input").selected_text(&sh.device_name).show_ui(ui,|ui| {
                        for d in reader.devices().values().filter(|d|!d.name.starts_with("RoWheel Virtual")) {
                            if ui.selectable_label(sh.matches(d),format!("{} ({})",d.name,d.id)).clicked() && !sh.matches(d) {
                                *sh=crate::shifter::Shifter{enabled:true,device_name:d.name.clone(),device_id:d.id.clone(),uuid:d.uuid,..Default::default()};
                                self.bind_gate=None; self.gate_reader=Default::default();
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (i,g) in crate::shifter::GATES.iter().enumerate() {
                            let label=if self.bind_gate==Some(i) {format!("{g}: move lever…")} else {format!("{g}: {}",sh.gates[i].map_or("unbound".into(),|c|c.to_string()))};
                            if ui.add_enabled(reader.devices().get(&sh.device_id).is_some_and(|d|sh.matches(d)),egui::Button::new(label)).clicked() {
                                self.bind_gate=Some(i); self.gate_reader=Default::default();
                            }
                        }
                    });
                    if let Some(i)=self.bind_gate {
                        ui.horizontal(|ui| {
                            if ui.button("Clear gate").clicked(){sh.gates[i]=None;self.bind_gate=None;}
                            if ui.button("Cancel binding").clicked(){self.bind_gate=None;}
                        });
                    }
                }
                if ui.button("Save shifter settings").clicked() {
                    self.status_message=cfg.save().map(|_|"Shifter settings saved".to_owned()).unwrap_or_else(|e|format!("Could not save: {e}"));
                }
            });
            ui.heading("Gamepad Output");
            ui.add_space(10.0);

            ui.columns(2, |columns| {
                columns[0].group(|ui| {
                    ui.label("Left Stick");
                    ui.horizontal(|ui| {
                        ui.label(format!("X: {:.2}", self.current_state.left_stick_x));
                        ui.label(format!("Y: {:.2}", self.current_state.left_stick_y));
                    });
                    let stick_x = (self.current_state.left_stick_x + 1.0) / 2.0;
                    ui.add(egui::ProgressBar::new(stick_x).text("Steering"));
                });

                columns[0].add_space(10.0);

                columns[0].group(|ui| {
                    ui.label("Triggers");
                    ui.add(egui::ProgressBar::new(self.current_state.left_trigger).text("Brake (LT)"));
                    ui.add(egui::ProgressBar::new(self.current_state.right_trigger).text("Throttle (RT)"));
                });

                columns[1].group(|ui| {
                    ui.label("Buttons");
                    ui.horizontal(|ui| {
                        let y_color = if self.current_state.buttons.y {
                            egui::Color32::YELLOW
                        } else {
                            egui::Color32::DARK_GRAY
                        };
                        let x_color = if self.current_state.buttons.x {
                            egui::Color32::BLUE
                        } else {
                            egui::Color32::DARK_GRAY
                        };

                        ui.label(egui::RichText::new("Y (Shift Up)").color(y_color));
                        ui.label(egui::RichText::new("X (Shift Down)").color(x_color));
                    });
                });

                columns[1].add_space(10.0);

                columns[1].group(|ui| {
                    ui.label("Clutch (Left Stick Y)");
                    let clutch_display = (self.current_state.left_stick_y + 1.0) / 2.0;
                    ui.add(egui::ProgressBar::new(clutch_display).text("Clutch"));
                });
            });

            if self.show_debug {
                ui.add_space(20.0);
                ui.separator();
                ui.heading("Debug Info");

                if let Some(ref config) = self.config {
                    ui.collapsing("Configuration", |ui| {
                        if let Some(ref s) = config.steering {
                            let raw_value = self.input_reader.as_ref()
                                .and_then(|r| r.state().get_axis(&s.device_id, s.axis_code));
                            ui.label(format!("Steering: axis {} cal=[{:.6}, {:.6}]",
                                s.axis_code, s.min_value, s.max_value));
                            ui.label(format!("  raw={:.6} out={:.6}",
                                raw_value.unwrap_or(0.0), self.current_state.left_stick_x));
                        }
                        if let Some(ref t) = config.throttle {
                            ui.label(format!("Throttle: {} axis {} [{:.2} - {:.2}]",
                                t.device_name, t.axis_code, t.min_value, t.max_value));
                        }
                        if let Some(ref b) = config.brake {
                            ui.label(format!("Brake: {} axis {} [{:.2} - {:.2}]",
                                b.device_name, b.axis_code, b.min_value, b.max_value));
                        }
                        if let Some(ref c) = config.clutch {
                            ui.label(format!("Clutch: {} axis {} [{:.2} - {:.2}]",
                                c.device_name, c.axis_code, c.min_value, c.max_value));
                        }
                        if let Some(ref su) = config.shift_up {
                            ui.label(format!("Shift Up: {} button {} (Y={})",
                                su.device_name, su.button_code, self.current_state.buttons.y));
                        }
                        if let Some(ref sd) = config.shift_down {
                            ui.label(format!("Shift Down: {} button {} (X={})",
                                sd.device_name, sd.button_code, self.current_state.buttons.x));
                        }
                    });
                }

                if let Some(ref reader) = self.input_reader {
                    ui.collapsing("Connected Devices", |ui| {
                        for (id, device) in reader.devices() {
                            ui.label(format!("{}: {} (FF: {})",
                                id, device.name, device.has_force_feedback));
                        }
                    });

                    ui.collapsing("Raw Button States", |ui| {
                        let state = reader.state();
                        for (device_id, buttons) in &state.buttons {
                            for (code, pressed) in buttons {
                                if *pressed {
                                    ui.label(format!("Device {} Button {}: PRESSED", device_id, code));
                                }
                            }
                        }
                    });
                }
            }
        });
    }
}

impl eframe::App for RoWheelApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        
        self.process_inputs();
        ctx.request_repaint();

        match self.mode {
            AppMode::Calibrating => self.render_calibration_ui(ctx),
            AppMode::Running => self.render_running_ui(ctx),
        }
    }
}
