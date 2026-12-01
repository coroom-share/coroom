pub fn remote_control_ready() -> Result<(), String> {
    #[cfg(all(target_os = "linux", feature = "linux-portal"))]
    {
        super::linux::remote_control()
    }
    #[cfg(all(target_os = "windows", feature = "windows-sendinput"))]
    {
        Ok(())
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "linux-portal"),
        all(target_os = "windows", feature = "windows-sendinput")
    )))]
    {
        Err("no injection backend built for this platform".to_owned())
    }
}

pub fn virtual_pads_ready() -> Result<(), String> {
    #[cfg(all(target_os = "linux", feature = "linux-portal"))]
    {
        super::linux::virtual_pads()
    }
    #[cfg(all(target_os = "windows", feature = "windows-vhid"))]
    {
        super::windows_vhid::ready()
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "linux-portal"),
        all(target_os = "windows", feature = "windows-vhid")
    )))]
    {
        Err("no virtual gamepad backend built for this platform".to_owned())
    }
}
