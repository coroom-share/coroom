use windows::Win32::System::Threading::{
    AVRT_PRIORITY_HIGH, AvSetMmThreadCharacteristicsW, AvSetMmThreadPriority,
};
use windows::core::w;

pub(crate) fn promote(_priority: u32) -> Result<&'static str, String> {
    let mut index = 0u32;
    let task = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut index) }
        .map_err(|err| format!("MMCSS: {err}"))?;
    unsafe { AvSetMmThreadPriority(task, AVRT_PRIORITY_HIGH) }
        .map_err(|err| format!("MMCSS: {err}"))?;
    Ok("MMCSS \"Pro Audio\"")
}
