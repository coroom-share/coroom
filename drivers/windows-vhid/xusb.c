#include "driver.h"

NTSTATUS
CoroomAddXusb(
    _In_ WDFDEVICE Device,
    _In_ PCOROOM_DEVICE_CONTEXT Context,
    _In_ UCHAR Slot)
{
    WDF_OBJECT_ATTRIBUTES attributes;
    WDF_IO_QUEUE_CONFIG queueConfig;
    WDF_TIMER_CONFIG timerConfig;
    PCOROOM_XUSB_CONTEXT xusb;
    NTSTATUS status;

    xusb = (PCOROOM_XUSB_CONTEXT)malloc(sizeof(*xusb));
    if (xusb == NULL) {
        return STATUS_INSUFFICIENT_RESOURCES;
    }
    RtlZeroMemory(xusb, sizeof(*xusb));
    xusb->Device = Device;
    xusb->Slot = Slot;
    Context->Xusb = xusb;

    WDF_OBJECT_ATTRIBUTES_INIT(&attributes);
    attributes.ParentObject = Device;
    status = WdfWaitLockCreate(&attributes, &xusb->Lock);
    if (!NT_SUCCESS(status)) {
        return status;
    }

    WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(&queueConfig, WdfIoQueueDispatchParallel);
    queueConfig.EvtIoDeviceControl = CoroomEvtXusbIoctl;
    status = WdfIoQueueCreate(Device, &queueConfig, WDF_NO_OBJECT_ATTRIBUTES, WDF_NO_HANDLE);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    WDF_IO_QUEUE_CONFIG_INIT(&queueConfig, WdfIoQueueDispatchManual);
    status = WdfIoQueueCreate(Device, &queueConfig, WDF_NO_OBJECT_ATTRIBUTES,
                              &xusb->WaitQueue);
    if (!NT_SUCCESS(status)) {
        return status;
    }

    WDF_TIMER_CONFIG_INIT_PERIODIC(&timerConfig, CoroomEvtXusbWatchdog,
                                   COROOM_WATCHDOG_PERIOD_MS);
    timerConfig.AutomaticSerialization = FALSE;
    WDF_OBJECT_ATTRIBUTES_INIT(&attributes);
    attributes.ParentObject = Device;
    status = WdfTimerCreate(&timerConfig, &attributes, &xusb->Watchdog);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    WDF_TIMER_CONFIG_INIT_PERIODIC(&timerConfig, CoroomEvtXusbPump, COROOM_XUSB_PUMP_MS);
    timerConfig.AutomaticSerialization = FALSE;
    WDF_OBJECT_ATTRIBUTES_INIT(&attributes);
    attributes.ParentObject = Device;
    status = WdfTimerCreate(&timerConfig, &attributes, &xusb->Pump);
    if (!NT_SUCCESS(status)) {
        return status;
    }

    return WdfDeviceCreateDeviceInterface(Device, &GUID_DEVINTERFACE_COROOM_XUSB, NULL);
}

static VOID
CoroomXusbPutGamepad(
    _Out_writes_bytes_(COROOM_XUSB_STATE_SIZE) UCHAR *State,
    _In_ const COROOM_VHID_XUSB_STATE *Gamepad)
{
    CoroomWriteU16(State + 0x0B, Gamepad->Buttons);
    State[0x0D] = Gamepad->LeftTrigger;
    State[0x0E] = Gamepad->RightTrigger;
    CoroomWriteU16(State + 0x0F, (USHORT)Gamepad->ThumbLX);
    CoroomWriteU16(State + 0x11, (USHORT)Gamepad->ThumbLY);
    CoroomWriteU16(State + 0x13, (USHORT)Gamepad->ThumbRX);
    CoroomWriteU16(State + 0x15, (USHORT)Gamepad->ThumbRY);
}

VOID
CoroomXusbBuildState(
    _In_ PCOROOM_XUSB_CONTEXT Xusb,
    _In_ BOOLEAN ForWait,
    _Out_writes_bytes_(COROOM_XUSB_STATE_SIZE) UCHAR *State)
{
    RtlZeroMemory(State, COROOM_XUSB_STATE_SIZE);
    CoroomWriteU16(State, COROOM_XUSB_VERSION);
    State[2] = ForWait ? 0x03 : 0x01;
    (VOID)WdfWaitLockAcquire(Xusb->Lock, NULL);
    CoroomWriteU32(State + 5, Xusb->PacketNumber);
    CoroomXusbPutGamepad(State, &Xusb->State);
    WdfWaitLockRelease(Xusb->Lock);
    if (ForWait) {
        State[9] = 0x00;
        State[10] = 0x14;
    }
}

VOID
CoroomXusbPumpOnce(
    _In_ PCOROOM_XUSB_CONTEXT Xusb)
{
    UCHAR state[COROOM_XUSB_STATE_SIZE];
    WDFREQUEST request;
    NTSTATUS status;

    if (!NT_SUCCESS(WdfIoQueueRetrieveNextRequest(Xusb->WaitQueue, &request))) {
        return;
    }
    CoroomXusbBuildState(Xusb, TRUE, state);
    status = CoroomCompleteWithBytes(request, state, sizeof(state));
    WdfRequestComplete(request, status);
}

VOID
CoroomEvtXusbPump(
    _In_ WDFTIMER Timer)
{
    PCOROOM_XUSB_CONTEXT xusb =
        CoroomGetDeviceContext((WDFDEVICE)WdfTimerGetParentObject(Timer))->Xusb;
    BOOLEAN active;

    (VOID)WdfWaitLockAcquire(xusb->Lock, NULL);
    active = (BOOLEAN)(xusb->Owner != NULL);
    WdfWaitLockRelease(xusb->Lock);
    if (active) {
        CoroomXusbPumpOnce(xusb);
    }
}

VOID
CoroomEvtXusbWatchdog(
    _In_ WDFTIMER Timer)
{
    PCOROOM_XUSB_CONTEXT xusb =
        CoroomGetDeviceContext((WDFDEVICE)WdfTimerGetParentObject(Timer))->Xusb;

    (VOID)WdfWaitLockAcquire(xusb->Lock, NULL);
    if (xusb->Owner != NULL && !xusb->Resting &&
        GetTickCount64() - xusb->LastStateTick >= COROOM_VHID_WATCHDOG_MS) {
        RtlZeroMemory(&xusb->State, sizeof(xusb->State));
        xusb->PacketNumber++;
        xusb->Resting = TRUE;
    }
    WdfWaitLockRelease(xusb->Lock);
}

VOID
CoroomXusbDeactivate(
    _In_ PCOROOM_XUSB_CONTEXT Xusb)
{
    WDFREQUEST request;
    BOOLEAN started;

    (VOID)WdfWaitLockAcquire(Xusb->Lock, NULL);
    Xusb->Owner = NULL;
    RtlZeroMemory(&Xusb->State, sizeof(Xusb->State));
    Xusb->Rumble.LeftMotor = 0;
    Xusb->Rumble.RightMotor = 0;
    Xusb->Rumble.Sequence++;
    started = Xusb->Started;
    WdfWaitLockRelease(Xusb->Lock);

    if (started) {
        WdfDeviceSetDeviceInterfaceState(Xusb->Device, &GUID_DEVINTERFACE_COROOM_XUSB, NULL,
                                         FALSE);
    }
    while (NT_SUCCESS(WdfIoQueueRetrieveNextRequest(Xusb->WaitQueue, &request))) {
        WdfRequestComplete(request, STATUS_DEVICE_NOT_CONNECTED);
    }
}
