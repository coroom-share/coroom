if (-not ('CoroomVhid.SetupApi' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

namespace CoroomVhid {
    public static class SetupApi {
        [StructLayout(LayoutKind.Sequential)]
        struct SP_DEVINFO_DATA {
            public uint cbSize;
            public Guid ClassGuid;
            public uint DevInst;
            public IntPtr Reserved;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct SP_PROPCHANGE_PARAMS {
            public uint cbSize;
            public uint InstallFunction;
            public uint StateChange;
            public uint Scope;
            public uint HwProfile;
        }

        const uint DICD_GENERATE_ID = 0x00000001;
        const uint SPDRP_HARDWAREID = 0x00000001;
        const uint SPDRP_SECURITY_SDS = 0x00000018;
        const uint DIF_REMOVE = 0x00000005;
        const uint DIF_PROPERTYCHANGE = 0x00000012;
        const uint DIF_REGISTERDEVICE = 0x00000019;
        const uint DICS_PROPCHANGE = 0x00000003;
        const uint DICS_FLAG_GLOBAL = 0x00000001;
        const uint DIREG_DEV = 0x00000001;
        const uint REG_DWORD = 4;
        static readonly IntPtr INVALID_HANDLE_VALUE = new IntPtr(-1);

        [DllImport("setupapi.dll", SetLastError = true)]
        static extern IntPtr SetupDiCreateDeviceInfoList(ref Guid ClassGuid, IntPtr hwndParent);

        [DllImport("setupapi.dll", SetLastError = true)]
        static extern IntPtr SetupDiCreateDeviceInfoList(IntPtr ClassGuid, IntPtr hwndParent);

        [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        static extern bool SetupDiCreateDeviceInfoW(IntPtr DeviceInfoSet, string DeviceName,
            ref Guid ClassGuid, string DeviceDescription, IntPtr hwndParent, uint CreationFlags,
            ref SP_DEVINFO_DATA DeviceInfoData);

        [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        static extern bool SetupDiOpenDeviceInfoW(IntPtr DeviceInfoSet, string DeviceInstanceId,
            IntPtr hwndParent, uint OpenFlags, ref SP_DEVINFO_DATA DeviceInfoData);

        [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        static extern bool SetupDiSetDeviceRegistryPropertyW(IntPtr DeviceInfoSet,
            ref SP_DEVINFO_DATA DeviceInfoData, uint Property, byte[] PropertyBuffer,
            uint PropertyBufferSize);

        [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        static extern bool SetupDiGetDeviceInstanceIdW(IntPtr DeviceInfoSet,
            ref SP_DEVINFO_DATA DeviceInfoData, StringBuilder DeviceInstanceId,
            int DeviceInstanceIdSize, out int RequiredSize);

        [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Unicode)]
        static extern IntPtr SetupDiCreateDevRegKeyW(IntPtr DeviceInfoSet,
            ref SP_DEVINFO_DATA DeviceInfoData, uint Scope, uint HwProfile, uint KeyType,
            IntPtr InfHandle, string InfSectionName);

        [DllImport("setupapi.dll", SetLastError = true)]
        static extern bool SetupDiSetClassInstallParamsW(IntPtr DeviceInfoSet,
            ref SP_DEVINFO_DATA DeviceInfoData, ref SP_PROPCHANGE_PARAMS ClassInstallParams,
            int ClassInstallParamsSize);

        [DllImport("setupapi.dll", SetLastError = true)]
        static extern bool SetupDiCallClassInstaller(uint InstallFunction, IntPtr DeviceInfoSet,
            ref SP_DEVINFO_DATA DeviceInfoData);

        [DllImport("setupapi.dll", SetLastError = true)]
        static extern bool SetupDiDestroyDeviceInfoList(IntPtr DeviceInfoSet);

        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
        static extern int RegSetValueExW(IntPtr hKey, string lpValueName, int Reserved,
            uint dwType, byte[] lpData, int cbData);

        [DllImport("advapi32.dll")]
        static extern int RegCloseKey(IntPtr hKey);

        static Win32Exception LastError(string what) {
            int code = Marshal.GetLastWin32Error();
            return new Win32Exception(code, what + ": " + new Win32Exception(code).Message);
        }

        static SP_DEVINFO_DATA NewData() {
            SP_DEVINFO_DATA data = new SP_DEVINFO_DATA();
            data.cbSize = (uint)Marshal.SizeOf(typeof(SP_DEVINFO_DATA));
            return data;
        }

        public static string CreateRootDevice(Guid classGuid, string deviceName,
                                              string hardwareId, string description,
                                              string slotValue, uint slot) {
            IntPtr set = SetupDiCreateDeviceInfoList(ref classGuid, IntPtr.Zero);
            if (set == INVALID_HANDLE_VALUE) {
                throw LastError("SetupDiCreateDeviceInfoList");
            }
            try {
                SP_DEVINFO_DATA data = NewData();
                if (!SetupDiCreateDeviceInfoW(set, deviceName, ref classGuid, description,
                                              IntPtr.Zero, DICD_GENERATE_ID, ref data)) {
                    throw LastError("SetupDiCreateDeviceInfo");
                }
                byte[] ids = Encoding.Unicode.GetBytes(hardwareId + "\0\0");
                if (!SetupDiSetDeviceRegistryPropertyW(set, ref data, SPDRP_HARDWAREID, ids,
                                                       (uint)ids.Length)) {
                    throw LastError("SetupDiSetDeviceRegistryProperty(SPDRP_HARDWAREID)");
                }
                if (!SetupDiCallClassInstaller(DIF_REGISTERDEVICE, set, ref data)) {
                    throw LastError("SetupDiCallClassInstaller(DIF_REGISTERDEVICE)");
                }
                try {
                    IntPtr key = SetupDiCreateDevRegKeyW(set, ref data, DICS_FLAG_GLOBAL, 0,
                                                         DIREG_DEV, IntPtr.Zero, null);
                    if (key == INVALID_HANDLE_VALUE) {
                        throw LastError("SetupDiCreateDevRegKey");
                    }
                    try {
                        int status = RegSetValueExW(key, slotValue, 0, REG_DWORD,
                                                    BitConverter.GetBytes(slot), 4);
                        if (status != 0) {
                            throw new Win32Exception(status, "RegSetValueEx(" + slotValue + ")");
                        }
                    } finally {
                        RegCloseKey(key);
                    }
                } catch {
                    SetupDiCallClassInstaller(DIF_REMOVE, set, ref data);
                    throw;
                }
                StringBuilder id = new StringBuilder(512);
                int required;
                if (!SetupDiGetDeviceInstanceIdW(set, ref data, id, id.Capacity, out required)) {
                    throw LastError("SetupDiGetDeviceInstanceId");
                }
                return id.ToString();
            } finally {
                SetupDiDestroyDeviceInfoList(set);
            }
        }

        public static void RemoveDevice(string instanceId) {
            WithDevice(instanceId, delegate(IntPtr set, ref SP_DEVINFO_DATA data) {
                if (!SetupDiCallClassInstaller(DIF_REMOVE, set, ref data)) {
                    throw LastError("SetupDiCallClassInstaller(DIF_REMOVE)");
                }
            });
        }

        delegate void DeviceAction(IntPtr set, ref SP_DEVINFO_DATA data);

        static void WithDevice(string instanceId, DeviceAction action) {
            IntPtr set = SetupDiCreateDeviceInfoList(IntPtr.Zero, IntPtr.Zero);
            if (set == INVALID_HANDLE_VALUE) {
                throw LastError("SetupDiCreateDeviceInfoList");
            }
            try {
                SP_DEVINFO_DATA data = NewData();
                if (!SetupDiOpenDeviceInfoW(set, instanceId, IntPtr.Zero, 0, ref data)) {
                    throw LastError("SetupDiOpenDeviceInfo(" + instanceId + ")");
                }
                action(set, ref data);
            } finally {
                SetupDiDestroyDeviceInfoList(set);
            }
        }
    }
}
'@
}
