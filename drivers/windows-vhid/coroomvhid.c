#include "driver.h"

NTSTATUS
DriverEntry(
    _In_ PDRIVER_OBJECT DriverObject,
    _In_ PUNICODE_STRING RegistryPath)
{
    WDF_DRIVER_CONFIG config;

    WDF_DRIVER_CONFIG_INIT(&config, CoroomEvtDeviceAdd);
    return WdfDriverCreate(DriverObject, RegistryPath, WDF_NO_OBJECT_ATTRIBUTES, &config,
                           WDF_NO_HANDLE);
}

static NTSTATUS
CoroomReadInitValue(
    _In_ PWDFDEVICE_INIT DeviceInit,
    _In_ PCWSTR Name,
    _Out_ ULONG *Value)
{
    UNICODE_STRING valueName;
    WDFKEY key;
    NTSTATUS status;

    *Value = 0;
    RtlInitUnicodeString(&valueName, Name);
    status = WdfFdoInitOpenRegistryKey(DeviceInit, PLUGPLAY_REGKEY_DEVICE, KEY_READ,
                                       WDF_NO_OBJECT_ATTRIBUTES, &key);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    status = WdfRegistryQueryULong(key, &valueName, Value);
    WdfRegistryClose(key);
    return status;
}

NTSTATUS
CoroomEvtDeviceAdd(
    _In_ WDFDRIVER Driver,
    _Inout_ PWDFDEVICE_INIT DeviceInit)
{
    WDF_PNPPOWER_EVENT_CALLBACKS pnpPower;
    WDF_FILEOBJECT_CONFIG fileConfig;
    WDF_OBJECT_ATTRIBUTES attributes;
    PCOROOM_DEVICE_CONTEXT context;
    WDFDEVICE device;
    ULONG kind = 0;
    ULONG slot = 0;
    NTSTATUS status;
    UNREFERENCED_PARAMETER(Driver);

    status = CoroomReadInitValue(DeviceInit, COROOM_KIND_VALUE, &kind);
    if (!NT_SUCCESS(status) ||
        (kind != COROOM_VHID_KIND_CONTROL && kind != COROOM_VHID_KIND_XUSB)) {
        return STATUS_DEVICE_CONFIGURATION_ERROR;
    }
    if (kind == COROOM_VHID_KIND_XUSB) {
        status = CoroomReadInitValue(DeviceInit, COROOM_VHID_SLOT_VALUE, &slot);
        if (!NT_SUCCESS(status) || slot >= COROOM_VHID_XUSB_SLOTS) {
            return STATUS_DEVICE_CONFIGURATION_ERROR;
        }
    }

    WDF_PNPPOWER_EVENT_CALLBACKS_INIT(&pnpPower);
    pnpPower.EvtDeviceD0Entry = CoroomEvtDeviceD0Entry;
    pnpPower.EvtDeviceD0Exit = CoroomEvtDeviceD0Exit;
    pnpPower.EvtDeviceSelfManagedIoInit = CoroomEvtSelfManagedIoInit;
    pnpPower.EvtDeviceSelfManagedIoCleanup = CoroomEvtSelfManagedIoCleanup;
    WdfDeviceInitSetPnpPowerEventCallbacks(DeviceInit, &pnpPower);

    WDF_FILEOBJECT_CONFIG_INIT(&fileConfig, WDF_NO_EVENT_CALLBACK, WDF_NO_EVENT_CALLBACK,
                               CoroomEvtFileCleanup);
    WdfDeviceInitSetFileObjectConfig(DeviceInit, &fileConfig, WDF_NO_OBJECT_ATTRIBUTES);

    WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attributes, COROOM_DEVICE_CONTEXT);
    attributes.EvtCleanupCallback = CoroomEvtDeviceCleanup;
    status = WdfDeviceCreate(&DeviceInit, &attributes, &device);
    if (!NT_SUCCESS(status)) {
        return status;
    }

    context = CoroomGetDeviceContext(device);
    context->Kind = (UCHAR)kind;

    status = WdfDeviceCreateDeviceInterface(device, &GUID_DEVINTERFACE_COROOM_VHID, NULL);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    if (kind == COROOM_VHID_KIND_XUSB) {
        return CoroomAddXusb(device, context, (UCHAR)slot);
    }
    return CoroomAddControl(device, context);
}

VOID
CoroomEvtDeviceCleanup(
    _In_ WDFOBJECT Object)
{
    PCOROOM_DEVICE_CONTEXT context = CoroomGetDeviceContext((WDFDEVICE)Object);

    free(context->Control);
    context->Control = NULL;
    free(context->Xusb);
    context->Xusb = NULL;
}

NTSTATUS
CoroomEvtDeviceD0Entry(
    _In_ WDFDEVICE Device,
    _In_ WDF_POWER_DEVICE_STATE PreviousState)
{
    PCOROOM_DEVICE_CONTEXT context = CoroomGetDeviceContext(Device);
    UNREFERENCED_PARAMETER(PreviousState);

    if (context->Control != NULL) {
        (VOID)WdfTimerStart(context->Control->Watchdog,
                            WDF_REL_TIMEOUT_IN_MS(COROOM_WATCHDOG_PERIOD_MS));
    }
    if (context->Xusb != NULL) {
        (VOID)WdfTimerStart(context->Xusb->Watchdog,
                            WDF_REL_TIMEOUT_IN_MS(COROOM_WATCHDOG_PERIOD_MS));
        (VOID)WdfTimerStart(context->Xusb->Pump, WDF_REL_TIMEOUT_IN_MS(COROOM_XUSB_PUMP_MS));
    }
    return STATUS_SUCCESS;
}

NTSTATUS
CoroomEvtDeviceD0Exit(
    _In_ WDFDEVICE Device,
    _In_ WDF_POWER_DEVICE_STATE TargetState)
{
    PCOROOM_DEVICE_CONTEXT context = CoroomGetDeviceContext(Device);
    UNREFERENCED_PARAMETER(TargetState);

    if (context->Control != NULL) {
        (VOID)WdfTimerStop(context->Control->Watchdog, TRUE);
    }
    if (context->Xusb != NULL) {
        (VOID)WdfTimerStop(context->Xusb->Watchdog, TRUE);
        (VOID)WdfTimerStop(context->Xusb->Pump, TRUE);
    }
    return STATUS_SUCCESS;
}

NTSTATUS
CoroomEvtSelfManagedIoInit(
    _In_ WDFDEVICE Device)
{
    PCOROOM_XUSB_CONTEXT xusb = CoroomGetDeviceContext(Device)->Xusb;
    BOOLEAN active;

    if (xusb == NULL) {
        return STATUS_SUCCESS;
    }
    (VOID)WdfWaitLockAcquire(xusb->Lock, NULL);
    xusb->Started = TRUE;
    active = (BOOLEAN)(xusb->Owner != NULL);
    WdfWaitLockRelease(xusb->Lock);
    WdfDeviceSetDeviceInterfaceState(Device, &GUID_DEVINTERFACE_COROOM_XUSB, NULL, active);
    return STATUS_SUCCESS;
}

VOID
CoroomEvtSelfManagedIoCleanup(
    _In_ WDFDEVICE Device)
{
    PCOROOM_DEVICE_CONTEXT context = CoroomGetDeviceContext(Device);

    if (context->Control != NULL) {
        CoroomDestroyAllPads(context->Control);
    }
    if (context->Xusb != NULL) {
        CoroomXusbDeactivate(context->Xusb);
    }
}

VOID
CoroomEvtFileCleanup(
    _In_ WDFFILEOBJECT FileObject)
{
    PCOROOM_DEVICE_CONTEXT context = CoroomGetDeviceContext(WdfFileObjectGetDevice(FileObject));
    BOOLEAN owner;

    if (context->Control != NULL) {
        CoroomDestroyAllPads(context->Control);
        (VOID)WdfWaitLockAcquire(context->Control->Lock, NULL);
        context->Control->OutputHead = 0;
        context->Control->OutputCount = 0;
        WdfWaitLockRelease(context->Control->Lock);
    }
    if (context->Xusb != NULL) {
        (VOID)WdfWaitLockAcquire(context->Xusb->Lock, NULL);
        owner = (BOOLEAN)(context->Xusb->Owner == FileObject);
        WdfWaitLockRelease(context->Xusb->Lock);
        if (owner) {
            CoroomXusbDeactivate(context->Xusb);
        }
    }
}
