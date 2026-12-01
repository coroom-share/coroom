use super::*;

impl VhidDevice for DriverHandle {
    fn create(&mut self, pad: u8, spec: &PadSpec) -> Result<(), InputError> {
        let request = create_request(pad, spec)?;
        control(&self.control, ioctl::CREATE, &request, &mut []).map_err(|err| {
            driver_error(
                DriverOp::Create,
                Some(pad + 1),
                win32_code(&err),
                &err.message(),
            )
        })?;
        Ok(())
    }

    fn destroy(&mut self, pad: u8) -> Result<(), InputError> {
        control(&self.control, ioctl::DESTROY, &[pad], &mut []).map_err(|err| {
            driver_error(
                DriverOp::Destroy,
                Some(pad + 1),
                win32_code(&err),
                &err.message(),
            )
        })?;
        Ok(())
    }

    fn input(&mut self, pad: u8, report: &[u8]) -> Result<(), InputError> {
        let request = input_request(pad, report)?;
        control(&self.control, ioctl::INPUT, &request, &mut []).map_err(|err| {
            driver_error(
                DriverOp::Report,
                Some(pad + 1),
                win32_code(&err),
                &err.message(),
            )
        })?;
        Ok(())
    }

    fn take_output(&mut self) -> Result<Option<DriverOutput>, InputError> {
        let mut out = vec![0u8; size::OUTPUT_HEADER + MAX_REPORT];
        let len = control(&self.control, ioctl::TAKE_OUTPUT, &[], &mut out).map_err(|err| {
            driver_error(DriverOp::Output, None, win32_code(&err), &err.message())
        })?;
        parse_output(&out[..len])
    }

    fn xusb_slots(&self) -> Vec<u8> {
        self.xusb.keys().copied().collect()
    }

    fn xusb_activate(&mut self, slot: u8, vendor: u16, product: u16) -> Result<(), InputError> {
        let mut id = [0u8; size::XUSB_ID];
        id[0..2].copy_from_slice(&vendor.to_le_bytes());
        id[2..4].copy_from_slice(&product.to_le_bytes());
        control(self.xusb(slot)?, ioctl::XUSB_ACTIVATE, &id, &mut []).map_err(|err| {
            driver_error(DriverOp::Create, None, win32_code(&err), &err.message())
        })?;
        Ok(())
    }

    fn xusb_deactivate(&mut self, slot: u8) -> Result<(), InputError> {
        control(self.xusb(slot)?, ioctl::XUSB_DEACTIVATE, &[], &mut []).map_err(|err| {
            driver_error(DriverOp::Destroy, None, win32_code(&err), &err.message())
        })?;
        Ok(())
    }

    fn xusb_state(&mut self, slot: u8, state: &XusbState) -> Result<(), InputError> {
        control(
            self.xusb(slot)?,
            ioctl::XUSB_STATE,
            &state.to_bytes(),
            &mut [],
        )
        .map_err(|err| driver_error(DriverOp::Report, None, win32_code(&err), &err.message()))?;
        Ok(())
    }

    fn xusb_rumble(&mut self, slot: u8) -> Result<XusbRumble, InputError> {
        let mut out = [0u8; size::XUSB_RUMBLE];
        let len = control(self.xusb(slot)?, ioctl::XUSB_RUMBLE, &[], &mut out).map_err(|err| {
            driver_error(DriverOp::Rumble, None, win32_code(&err), &err.message())
        })?;
        XusbRumble::parse(&out[..len])
    }
}
