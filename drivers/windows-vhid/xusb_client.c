#include "driver.h"

NTSTATUS
CoroomXusbActivate(
    _In_ PCOROOM_XUSB_CONTEXT Xusb,
    _In_ WDFREQUEST Request,
    _In_opt_ WDFFILEOBJECT File)
{
    COROOM_VHID_XUSB_ID id;
    PVOID input;
    size_t inputLength;
    BOOLEAN started;
    NTSTATUS status;

    if (File == NULL) {
        return STATUS_ACCESS_DENIED;
    }
    status = WdfRequestRetrieveInputBuffer(Request, sizeof(id), &input, &inputLength);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    if (inputLength != sizeof(id)) {
        return STATUS_INVALID_PARAMETER;
    }
    RtlCopyMemory(&id, input, sizeof(id));

    (VOID)WdfWaitLockAcquire(Xusb->Lock, NULL);
    if (Xusb->Owner != NULL && Xusb->Owner != File) {
        WdfWaitLockRelease(Xusb->Lock);
        return STATUS_DEVICE_BUSY;
    }
    Xusb->Owner = File;
    Xusb->VendorId = id.VendorId != 0 ? id.VendorId : COROOM_VHID_XBOX360_VENDOR_ID;
    Xusb->ProductId = id.ProductId != 0 ? id.ProductId : COROOM_VHID_XBOX360_PRODUCT_ID;
    RtlZeroMemory(&Xusb->State, sizeof(Xusb->State));
    Xusb->PacketNumber++;
    Xusb->LastStateTick = GetTickCount64();
    Xusb->Resting = FALSE;
    Xusb->Rumble.LeftMotor = 0;
    Xusb->Rumble.RightMotor = 0;
    Xusb->Rumble.Sequence++;
    started = Xusb->Started;
    WdfWaitLockRelease(Xusb->Lock);

    if (started) {
        WdfDeviceSetDeviceInterfaceState(Xusb->Device, &GUID_DEVINTERFACE_COROOM_XUSB, NULL,
                                         TRUE);
    }
    return STATUS_SUCCESS;
}

NTSTATUS
CoroomXusbSetState(
    _In_ PCOROOM_XUSB_CONTEXT Xusb,
    _In_ WDFREQUEST Request,
    _In_opt_ WDFFILEOBJECT File)
{
    COROOM_VHID_XUSB_STATE state;
    PVOID input;
    size_t inputLength;
    BOOLEAN changed;
    NTSTATUS status;

    status = WdfRequestRetrieveInputBuffer(Request, sizeof(state), &input, &inputLength);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    if (inputLength != sizeof(state)) {
        return STATUS_INVALID_PARAMETER;
    }
    RtlCopyMemory(&state, input, sizeof(state));

    (VOID)WdfWaitLockAcquire(Xusb->Lock, NULL);
    if (File == NULL || Xusb->Owner != File) {
        WdfWaitLockRelease(Xusb->Lock);
        return STATUS_ACCESS_DENIED;
    }
    changed = (BOOLEAN)!RtlEqualMemory(&Xusb->State, &state, sizeof(state));
    if (changed || Xusb->Resting) {
        RtlCopyMemory(&Xusb->State, &state, sizeof(state));
        Xusb->PacketNumber++;
    }
    Xusb->LastStateTick = GetTickCount64();
    Xusb->Resting = FALSE;
    WdfWaitLockRelease(Xusb->Lock);

    if (changed) {
        CoroomXusbPumpOnce(Xusb);
    }
    return STATUS_SUCCESS;
}

#define COROOM_XUSB_SET_STATE_SIZE 5
#define COROOM_XUSB_SET_LED 0x01
#define COROOM_XUSB_SET_VIBRATION 0x02

NTSTATUS
CoroomXusbGameSetState(
    _In_ PCOROOM_XUSB_CONTEXT Xusb,
    _In_ WDFREQUEST Request)
{
    UCHAR request[COROOM_XUSB_SET_STATE_SIZE];
    PVOID input;
    size_t inputLength;
    NTSTATUS status;

    status = WdfRequestRetrieveInputBuffer(Request, COROOM_XUSB_SET_STATE_SIZE, &input,
                                           &inputLength);
    if (!NT_SUCCESS(status)) {
        return STATUS_SUCCESS;
    }
    RtlCopyMemory(request, input, sizeof(request));
    if ((request[4] & COROOM_XUSB_SET_VIBRATION) == 0) {
        return STATUS_SUCCESS;
    }

    (VOID)WdfWaitLockAcquire(Xusb->Lock, NULL);
    Xusb->Rumble.LeftMotor = (USHORT)((USHORT)request[2] * 257);
    Xusb->Rumble.RightMotor = (USHORT)((USHORT)request[3] * 257);
    Xusb->Rumble.Sequence++;
    WdfWaitLockRelease(Xusb->Lock);
    return STATUS_SUCCESS;
}

NTSTATUS
CoroomXusbTakeRumble(
    _In_ PCOROOM_XUSB_CONTEXT Xusb,
    _In_ WDFREQUEST Request,
    _In_opt_ WDFFILEOBJECT File)
{
    COROOM_VHID_XUSB_RUMBLE rumble;

    (VOID)WdfWaitLockAcquire(Xusb->Lock, NULL);
    if (File == NULL || Xusb->Owner != File) {
        WdfWaitLockRelease(Xusb->Lock);
        return STATUS_ACCESS_DENIED;
    }
    RtlCopyMemory(&rumble, &Xusb->Rumble, sizeof(rumble));
    WdfWaitLockRelease(Xusb->Lock);
    return CoroomCompleteWithBytes(Request, &rumble, sizeof(rumble));
}
