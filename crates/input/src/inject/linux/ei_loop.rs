use super::*;

pub(super) fn ei_loop(
    context: &ei::Context,
    state: &Mutex<EiState>,
    ready: &mpsc::Sender<Result<(), String>>,
) {
    let (connection, events) =
        match context.handshake_blocking("coroom", ei::handshake::ContextType::Sender) {
            Ok(pair) => pair,
            Err(err) => {
                let _ = ready.send(Err(format!("the EI handshake failed: {err}")));
                return;
            }
        };
    lock(state).connection = Some(connection.clone());
    let mut announced = false;
    for event in events {
        let event = match event {
            Ok(event) => event,
            Err(err) => {
                lock(state).disconnected = Some(err.to_string());
                break;
            }
        };
        match event {
            EiEvent::SeatAdded(added) => {
                added.seat.bind_capabilities(
                    DeviceCapability::Pointer
                        | DeviceCapability::PointerAbsolute
                        | DeviceCapability::Keyboard
                        | DeviceCapability::Scroll
                        | DeviceCapability::Button,
                );
                let _ = connection.flush();
            }
            EiEvent::DeviceAdded(added) => {
                debug!(name = ?added.device.name(), "EI: device");
                lock(state).devices.push(EiDevice::new(added.device));
            }
            EiEvent::DeviceResumed(resumed) => {
                let mut state = lock(state);
                let sequence = state.sequence;
                state.sequence = state.sequence.wrapping_add(1);
                resumed
                    .device
                    .device()
                    .start_emulating(resumed.serial, sequence);
                for device in &mut state.devices {
                    if device.device == resumed.device {
                        device.resumed = true;
                    }
                }
                drop(state);
                let _ = connection.flush();
                if !announced {
                    announced = true;
                    let _ = ready.send(Ok(()));
                }
            }
            EiEvent::DevicePaused(paused) => {
                for device in &mut lock(state).devices {
                    if device.device == paused.device {
                        device.resumed = false;
                    }
                }
            }
            EiEvent::KeyboardModifiers(modifiers) => {
                for device in &mut lock(state).devices {
                    if device.device == modifiers.device {
                        device.keyboard = KeyboardState {
                            group: modifiers.group,
                            latched: modifiers.latched,
                            locked: modifiers.locked,
                        };
                    }
                }
            }
            EiEvent::DeviceRemoved(removed) => {
                lock(state)
                    .devices
                    .retain(|device| device.device != removed.device);
            }
            EiEvent::Disconnected(disconnected) => {
                lock(state).disconnected = Some(
                    disconnected
                        .explanation
                        .unwrap_or_else(|| format!("{:?}", disconnected.reason)),
                );
                break;
            }
            _ => {}
        }
    }
    let mut state = lock(state);
    state.devices.clear();
    state
        .disconnected
        .get_or_insert_with(|| "connection closed".to_owned());
}
