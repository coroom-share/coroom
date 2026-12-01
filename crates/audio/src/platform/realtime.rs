#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use self::linux::promote;

#[cfg(all(target_os = "windows", feature = "wasapi"))]
#[allow(unsafe_code)]
mod windows;
#[cfg(all(target_os = "windows", feature = "wasapi"))]
pub(crate) use self::windows::promote;

#[cfg(all(target_os = "android", feature = "aaudio"))]
mod android;
#[cfg(all(target_os = "android", feature = "aaudio"))]
pub(crate) use self::android::promote;

#[cfg(not(any(
    target_os = "linux",
    all(target_os = "windows", feature = "wasapi"),
    all(target_os = "android", feature = "aaudio")
)))]
pub(crate) fn promote(_priority: u32) -> Result<&'static str, String> {
    Err("no real-time priority on this platform".to_owned())
}
