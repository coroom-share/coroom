#ifndef COROOMVHID_DRIVER_H
#define COROOMVHID_DRIVER_H

#define WIN32_NO_STATUS
#include <windows.h>
#undef WIN32_NO_STATUS
#include <ntstatus.h>
#include <winioctl.h>
#include <initguid.h>
#include <stdlib.h>
#include <string.h>

#include <wdf.h>
#include <hidclass.h>
#include <vhf.h>

#include "coroom_vhid.h"

DEFINE_GUID(GUID_DEVINTERFACE_COROOM_VHID,
    0x7c6b2c3e, 0x55d1, 0x4c7a, 0x9c, 0x4b, 0x2e, 0x0b, 0x6f, 0x1d, 0x8a, 0x41);

DEFINE_GUID(GUID_DEVINTERFACE_COROOM_XUSB,
    0xec87f1e3, 0xc13b, 0x4100, 0xb5, 0xf7, 0x8b, 0x84, 0xd5, 0x42, 0x60, 0xcb);

#define COROOM_KIND_VALUE L"CoroomKind"

#define COROOM_WATCHDOG_PERIOD_MS 250

#define COROOM_XUSB_PUMP_MS 8

struct _COROOM_CONTROL_CONTEXT;

typedef struct _COROOM_PAD {
    struct _COROOM_CONTROL_CONTEXT *Control;
    UCHAR Number;
    VHFHANDLE Vhf;
    WDFIOTARGET Target;
    UCHAR *Descriptor;
    USHORT DescriptorLength;
    BOOLEAN Numbered;
    BOOLEAN Live;
    UCHAR *Features;
    USHORT FeaturesLength;
    UCHAR Neutral[COROOM_VHID_MAX_REPORT];
    USHORT NeutralLength;
    UCHAR LastInput[COROOM_VHID_MAX_REPORT];
    USHORT LastInputLength;
    ULONGLONG LastInputTick;
    BOOLEAN Resting;
} COROOM_PAD, *PCOROOM_PAD;

typedef struct _COROOM_OUTPUT_ENTRY {
    COROOM_VHID_OUTPUT Header;
    UCHAR Data[COROOM_VHID_MAX_REPORT];
} COROOM_OUTPUT_ENTRY;

typedef struct _COROOM_CONTROL_CONTEXT {
    WDFDEVICE Device;
    WDFWAITLOCK Lock;
    WDFTIMER Watchdog;
    COROOM_PAD Pads[COROOM_VHID_MAX_PADS];
    COROOM_OUTPUT_ENTRY Outputs[COROOM_VHID_MAX_OUTPUTS];
    ULONG OutputHead;
    ULONG OutputCount;
} COROOM_CONTROL_CONTEXT, *PCOROOM_CONTROL_CONTEXT;

typedef struct _COROOM_XUSB_CONTEXT {
    WDFDEVICE Device;
    WDFWAITLOCK Lock;
    WDFQUEUE WaitQueue;
    WDFTIMER Pump;
    WDFTIMER Watchdog;
    UCHAR Slot;
    BOOLEAN Started;
    WDFFILEOBJECT Owner;
    USHORT VendorId;
    USHORT ProductId;
    COROOM_VHID_XUSB_STATE State;
    ULONG PacketNumber;
    ULONGLONG LastStateTick;
    BOOLEAN Resting;
    COROOM_VHID_XUSB_RUMBLE Rumble;
} COROOM_XUSB_CONTEXT, *PCOROOM_XUSB_CONTEXT;

typedef struct _COROOM_DEVICE_CONTEXT {
    UCHAR Kind;
    PCOROOM_CONTROL_CONTEXT Control;
    PCOROOM_XUSB_CONTEXT Xusb;
} COROOM_DEVICE_CONTEXT, *PCOROOM_DEVICE_CONTEXT;

WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(COROOM_DEVICE_CONTEXT, CoroomGetDeviceContext)

DRIVER_INITIALIZE DriverEntry;
EVT_WDF_DRIVER_DEVICE_ADD CoroomEvtDeviceAdd;
EVT_WDF_OBJECT_CONTEXT_CLEANUP CoroomEvtDeviceCleanup;
EVT_WDF_DEVICE_D0_ENTRY CoroomEvtDeviceD0Entry;
EVT_WDF_DEVICE_D0_EXIT CoroomEvtDeviceD0Exit;
EVT_WDF_DEVICE_SELF_MANAGED_IO_INIT CoroomEvtSelfManagedIoInit;
EVT_WDF_DEVICE_SELF_MANAGED_IO_CLEANUP CoroomEvtSelfManagedIoCleanup;
EVT_WDF_FILE_CLEANUP CoroomEvtFileCleanup;
EVT_WDF_IO_QUEUE_IO_DEVICE_CONTROL CoroomEvtControlIoctl;
EVT_WDF_IO_QUEUE_IO_DEVICE_CONTROL CoroomEvtXusbIoctl;
EVT_WDF_TIMER CoroomEvtControlWatchdog;
EVT_WDF_TIMER CoroomEvtXusbWatchdog;
EVT_WDF_TIMER CoroomEvtXusbPump;
EVT_VHF_ASYNC_OPERATION CoroomEvtVhfGetFeature;
EVT_VHF_ASYNC_OPERATION CoroomEvtVhfSetFeature;
EVT_VHF_ASYNC_OPERATION CoroomEvtVhfWriteReport;
EVT_VHF_ASYNC_OPERATION CoroomEvtVhfGetInputReport;

#define IOCTL_XUSB_GET_INFORMATION 0x80006000
#define IOCTL_XUSB_GET_CAPABILITIES 0x8000E004
#define IOCTL_XUSB_GET_LED_STATE 0x8000E008
#define IOCTL_XUSB_GET_STATE 0x8000E00C
#define IOCTL_XUSB_SET_STATE 0x8000A010
#define IOCTL_XUSB_WAIT_GUIDE 0x8000E014
#define IOCTL_XUSB_GET_BATTERY_INFO 0x8000E018
#define IOCTL_XUSB_POWER_INFO 0x80006380
#define IOCTL_XUSB_WAIT_FOR_INPUT 0x8000E3AC
#define IOCTL_XUSB_GET_INFORMATION_EX 0x8000E3FC

#define COROOM_XUSB_VERSION 0x0103
#define COROOM_XUSB_STATE_SIZE 29

NTSTATUS CoroomCompleteWithBytes(_In_ WDFREQUEST Request,
                                 _In_reads_bytes_(Length) const VOID *Source, _In_ size_t Length);
USHORT CoroomReadU16(_In_reads_bytes_(2) const UCHAR *Bytes);
VOID CoroomWriteU16(_Out_writes_bytes_(2) UCHAR *Bytes, _In_ USHORT Value);
VOID CoroomWriteU32(_Out_writes_bytes_(4) UCHAR *Bytes, _In_ ULONG Value);

NTSTATUS CoroomAddControl(_In_ WDFDEVICE Device, _In_ PCOROOM_DEVICE_CONTEXT Context);
VOID CoroomDestroyPad(_In_ PCOROOM_PAD Pad);
VOID CoroomDestroyAllPads(_In_ PCOROOM_CONTROL_CONTEXT Control);
BOOLEAN CoroomFeaturesAreValid(_In_reads_bytes_(Length) const UCHAR *Features,
                               _In_ USHORT Length);
BOOLEAN CoroomDescriptorHasReportIds(_In_reads_bytes_(Length) const UCHAR *Descriptor,
                                     _In_ USHORT Length);
NTSTATUS CoroomCreatePad(_In_ PCOROOM_CONTROL_CONTEXT Control, _In_ WDFREQUEST Request);
NTSTATUS CoroomDestroyRequest(_In_ PCOROOM_CONTROL_CONTEXT Control, _In_ WDFREQUEST Request);

NTSTATUS CoroomAddXusb(_In_ WDFDEVICE Device, _In_ PCOROOM_DEVICE_CONTEXT Context,
                       _In_ UCHAR Slot);
VOID CoroomXusbBuildState(_In_ PCOROOM_XUSB_CONTEXT Xusb, _In_ BOOLEAN ForWait,
                          _Out_writes_bytes_(COROOM_XUSB_STATE_SIZE) UCHAR *State);
VOID CoroomXusbPumpOnce(_In_ PCOROOM_XUSB_CONTEXT Xusb);
VOID CoroomXusbDeactivate(_In_ PCOROOM_XUSB_CONTEXT Xusb);
NTSTATUS CoroomXusbActivate(_In_ PCOROOM_XUSB_CONTEXT Xusb, _In_ WDFREQUEST Request,
                            _In_opt_ WDFFILEOBJECT File);
NTSTATUS CoroomXusbSetState(_In_ PCOROOM_XUSB_CONTEXT Xusb, _In_ WDFREQUEST Request,
                            _In_opt_ WDFFILEOBJECT File);
NTSTATUS CoroomXusbGameSetState(_In_ PCOROOM_XUSB_CONTEXT Xusb, _In_ WDFREQUEST Request);
NTSTATUS CoroomXusbTakeRumble(_In_ PCOROOM_XUSB_CONTEXT Xusb, _In_ WDFREQUEST Request,
                              _In_opt_ WDFFILEOBJECT File);

#endif
