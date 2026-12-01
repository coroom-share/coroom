use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidOrigin {
    pub parent: String,
    pub class: GUID,
    pub service: Option<String>,
    pub hardware_ids: Vec<String>,
}

impl HidOrigin {
    #[allow(unsafe_code)]
    pub fn of(path: &CStr) -> Option<HidOrigin> {
        let interface: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let instance = property(|kind, buffer, size| unsafe {
            CM_Get_Device_Interface_PropertyW(
                PCWSTR(interface.as_ptr()),
                &DEVPKEY_Device_InstanceId,
                kind,
                buffer,
                size,
                0,
            )
        })?;
        let mut node = 0u32;
        let found = unsafe {
            CM_Locate_DevNodeW(
                &mut node,
                PCWSTR(instance.as_ptr()),
                CM_LOCATE_DEVNODE_NORMAL,
            )
        };
        if found != CR_SUCCESS {
            return None;
        }
        let mut parent = 0u32;
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS {
            return None;
        }
        let class = node_property(parent, &DEVPKEY_Device_ClassGuid)?;
        let class = <[u8; 16]>::try_from(units_to_bytes(&class).get(..16)?).ok()?;
        Some(HidOrigin {
            parent: node_property(parent, &DEVPKEY_Device_InstanceId)
                .map(|id| text(&id))
                .unwrap_or_default(),
            class: GUID::from_values(
                u32::from_le_bytes([class[0], class[1], class[2], class[3]]),
                u16::from_le_bytes([class[4], class[5]]),
                u16::from_le_bytes([class[6], class[7]]),
                [
                    class[8], class[9], class[10], class[11], class[12], class[13], class[14],
                    class[15],
                ],
            ),
            service: node_property(parent, &DEVPKEY_Device_Service).map(|name| text(&name)),
            hardware_ids: node_property(parent, &DEVPKEY_Device_HardwareIds)
                .map(|ids| texts(&ids))
                .unwrap_or_default(),
        })
    }

    pub fn usb_revision(&self) -> Option<u16> {
        crate::hidtrace::usb_revision(self.hardware_ids.iter().map(String::as_str))
    }

    pub fn from_device(&self) -> bool {
        self.class == GUID_DEVCLASS_HIDCLASS
    }
}

#[allow(unsafe_code)]
fn node_property(node: u32, key: &DEVPROPKEY) -> Option<Vec<u16>> {
    property(|kind, buffer, size| unsafe {
        CM_Get_DevNode_PropertyW(node, key, kind, buffer, size, 0)
    })
}

fn property(
    get: impl Fn(*mut DEVPROPTYPE, Option<*mut u8>, *mut u32) -> CONFIGRET,
) -> Option<Vec<u16>> {
    let mut kind = DEVPROPTYPE(0);
    let mut size = 0u32;
    let _ = get(&mut kind, None, &mut size);
    if size == 0 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    let mut capacity = u32::try_from(buffer.len() * 2).ok()?;
    if get(&mut kind, Some(buffer.as_mut_ptr().cast()), &mut capacity) != CR_SUCCESS {
        return None;
    }
    Some(buffer)
}

fn units_to_bytes(units: &[u16]) -> Vec<u8> {
    units.iter().flat_map(|unit| unit.to_le_bytes()).collect()
}

fn text(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

fn texts(units: &[u16]) -> Vec<String> {
    units
        .split(|unit| *unit == 0)
        .filter(|part| !part.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}
