#include "driver.h"

static VOID
CoroomXusbStandard(
    _In_ PCOROOM_XUSB_CONTEXT Xusb,
    _In_ WDFREQUEST Request,
    _In_ size_t OutputBufferLength,
    _In_ ULONG IoControlCode)
{
    UCHAR buffer[64];
    USHORT vendor;
    USHORT product;
    size_t length = 0;
    NTSTATUS status = STATUS_SUCCESS;

    (VOID)WdfWaitLockAcquire(Xusb->Lock, NULL);
    vendor = Xusb->VendorId;
    product = Xusb->ProductId;
    WdfWaitLockRelease(Xusb->Lock);
    RtlZeroMemory(buffer, sizeof(buffer));

    switch (IoControlCode) {
    case IOCTL_XUSB_GET_INFORMATION:
        CoroomWriteU16(buffer, COROOM_XUSB_VERSION);
        buffer[2] = 0x01;
        CoroomWriteU16(buffer + 8, vendor);
        CoroomWriteU16(buffer + 10, product);
        length = 12;
        break;
    case IOCTL_XUSB_GET_INFORMATION_EX:
        CoroomWriteU16(buffer, COROOM_XUSB_VERSION);
        buffer[2] = 0x01;
        buffer[3] = 0x01;
        CoroomWriteU16(buffer + 8, vendor);
        CoroomWriteU16(buffer + 10, product);
        length = OutputBufferLength < sizeof(buffer) ? OutputBufferLength : sizeof(buffer);
        break;
    case IOCTL_XUSB_GET_CAPABILITIES: {
        static const UCHAR capsV1[24] = {
            0x03, 0x01, 0x00, 0x01, 0xFF, 0xF7, 0xFF, 0xFF,
            0xC0, 0xFF, 0xC0, 0xFF, 0xC0, 0xFF, 0xC0, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF,
        };
        static const UCHAR capsV2Tail[20] = {
            0xFF, 0xF7, 0xFF, 0xFF,
            0xC0, 0xFF, 0xC0, 0xFF, 0xC0, 0xFF, 0xC0, 0xFF,
            0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF,
        };
        if (OutputBufferLength >= 36) {
            buffer[0] = 0x03;
            buffer[1] = 0x01;
            buffer[2] = 0x01;
            buffer[3] = 0x01;
            buffer[4] = 0x0C;
            buffer[5] = 0x00;
            CoroomWriteU16(buffer + 6, vendor);
            CoroomWriteU16(buffer + 8, product);
            buffer[10] = 0x10;
            buffer[11] = 0x01;
            buffer[12] = Xusb->Slot;
            buffer[13] = 0xFA;
            buffer[14] = 0x34;
            buffer[15] = 0x22;
            RtlCopyMemory(buffer + 16, capsV2Tail, sizeof(capsV2Tail));
            length = 36;
        } else {
            RtlCopyMemory(buffer, capsV1, sizeof(capsV1));
            length = 24;
        }
        break;
    }
    case IOCTL_XUSB_GET_STATE:
        CoroomXusbBuildState(Xusb, FALSE, buffer);
        length = COROOM_XUSB_STATE_SIZE;
        break;
    case IOCTL_XUSB_GET_LED_STATE:
        buffer[2] = (UCHAR)(0x06 + Xusb->Slot);
        length = 3;
        break;
    case IOCTL_XUSB_GET_BATTERY_INFO:
        buffer[2] = 0x01;
        buffer[3] = 0x03;
        length = 4;
        break;
    case IOCTL_XUSB_SET_STATE:
        status = CoroomXusbGameSetState(Xusb, Request);
        length = 0;
        break;
    case IOCTL_XUSB_POWER_INFO:
        length = 0;
        break;
    case IOCTL_XUSB_WAIT_GUIDE:
        status = STATUS_INVALID_DEVICE_REQUEST;
        break;
    default:
        status = STATUS_INVALID_DEVICE_REQUEST;
        break;
    }
    if (NT_SUCCESS(status) && length > 0) {
        status = CoroomCompleteWithBytes(Request, buffer, length);
    }
    WdfRequestComplete(Request, status);
}

VOID
CoroomEvtXusbIoctl(
    _In_ WDFQUEUE Queue,
    _In_ WDFREQUEST Request,
    _In_ size_t OutputBufferLength,
    _In_ size_t InputBufferLength,
    _In_ ULONG IoControlCode)
{
    PCOROOM_XUSB_CONTEXT xusb = CoroomGetDeviceContext(WdfIoQueueGetDevice(Queue))->Xusb;
    WDFFILEOBJECT file = WdfRequestGetFileObject(Request);
    COROOM_VHID_INFO info;
    BOOLEAN active;
    NTSTATUS status;

    UNREFERENCED_PARAMETER(InputBufferLength);

    switch (IoControlCode) {
    case COROOM_VHID_IOCTL_GET_INFO:
        RtlZeroMemory(&info, sizeof(info));
        info.ProtocolVersion = COROOM_VHID_PROTOCOL_VERSION;
        info.Kind = COROOM_VHID_KIND_XUSB;
        info.Slot = xusb->Slot;
        (VOID)WdfWaitLockAcquire(xusb->Lock, NULL);
        info.Active = (UCHAR)(xusb->Owner != NULL ? 1 : 0);
        WdfWaitLockRelease(xusb->Lock);
        status = CoroomCompleteWithBytes(Request, &info, sizeof(info));
        break;
    case COROOM_VHID_IOCTL_XUSB_ACTIVATE:
        status = CoroomXusbActivate(xusb, Request, file);
        break;
    case COROOM_VHID_IOCTL_XUSB_DEACTIVATE:
        (VOID)WdfWaitLockAcquire(xusb->Lock, NULL);
        active = (BOOLEAN)(file != NULL && xusb->Owner == file);
        WdfWaitLockRelease(xusb->Lock);
        if (active) {
            CoroomXusbDeactivate(xusb);
            status = STATUS_SUCCESS;
        } else {
            status = STATUS_ACCESS_DENIED;
        }
        break;
    case COROOM_VHID_IOCTL_XUSB_STATE:
        status = CoroomXusbSetState(xusb, Request, file);
        break;
    case COROOM_VHID_IOCTL_XUSB_RUMBLE:
        status = CoroomXusbTakeRumble(xusb, Request, file);
        break;
    default:
        (VOID)WdfWaitLockAcquire(xusb->Lock, NULL);
        active = (BOOLEAN)(xusb->Owner != NULL);
        WdfWaitLockRelease(xusb->Lock);
        if (!active) {
            status = STATUS_DEVICE_NOT_CONNECTED;
            break;
        }
        if (IoControlCode == IOCTL_XUSB_WAIT_FOR_INPUT) {
            status = WdfRequestForwardToIoQueue(Request, xusb->WaitQueue);
            if (NT_SUCCESS(status)) {
                return;
            }
            break;
        }
        CoroomXusbStandard(xusb, Request, OutputBufferLength, IoControlCode);
        return;
    }
    WdfRequestComplete(Request, status);
}
