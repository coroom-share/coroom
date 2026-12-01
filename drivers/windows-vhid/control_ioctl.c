#include "driver.h"

static NTSTATUS
CoroomSubmitLocked(
    _In_ PCOROOM_PAD Pad,
    _In_reads_bytes_(Length) UCHAR *Report,
    _In_ USHORT Length)
{
    HID_XFER_PACKET packet;

    if (!Pad->Live || Pad->Vhf == NULL) {
        return STATUS_DEVICE_NOT_CONNECTED;
    }
    packet.reportBuffer = Report;
    packet.reportBufferLen = Length;
    packet.reportId = Pad->Numbered ? Report[0] : 0;
    return VhfReadReportSubmit(Pad->Vhf, &packet);
}

static NTSTATUS
CoroomInput(
    _In_ PCOROOM_CONTROL_CONTEXT Control,
    _In_ WDFREQUEST Request)
{
    COROOM_VHID_INPUT header;
    PCOROOM_PAD pad;
    PVOID input;
    size_t inputLength;
    NTSTATUS status;

    status = WdfRequestRetrieveInputBuffer(Request, sizeof(header), &input, &inputLength);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    RtlCopyMemory(&header, input, sizeof(header));
    if (header.Pad >= COROOM_VHID_MAX_PADS || header.Length == 0 ||
        header.Length > COROOM_VHID_MAX_REPORT ||
        inputLength != sizeof(header) + (size_t)header.Length) {
        return STATUS_INVALID_PARAMETER;
    }
    pad = &Control->Pads[header.Pad];

    (VOID)WdfWaitLockAcquire(Control->Lock, NULL);
    RtlCopyMemory(pad->LastInput, (const UCHAR *)input + sizeof(header), header.Length);
    pad->LastInputLength = header.Length;
    pad->LastInputTick = GetTickCount64();
    pad->Resting = FALSE;
    status = CoroomSubmitLocked(pad, pad->LastInput, header.Length);
    WdfWaitLockRelease(Control->Lock);
    return status;
}

static NTSTATUS
CoroomTakeOutput(
    _In_ PCOROOM_CONTROL_CONTEXT Control,
    _In_ WDFREQUEST Request)
{
    COROOM_OUTPUT_ENTRY entry = {0};
    PVOID buffer;
    size_t bufferLength;
    BOOLEAN found = FALSE;
    size_t length;
    NTSTATUS status;

    status = WdfRequestRetrieveOutputBuffer(Request,
                                            COROOM_VHID_OUTPUT_HEADER_SIZE + COROOM_VHID_MAX_REPORT,
                                            &buffer, &bufferLength);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    (VOID)WdfWaitLockAcquire(Control->Lock, NULL);
    if (Control->OutputCount > 0) {
        RtlCopyMemory(&entry, &Control->Outputs[Control->OutputHead], sizeof(entry));
        Control->OutputHead = (Control->OutputHead + 1) % COROOM_VHID_MAX_OUTPUTS;
        Control->OutputCount--;
        found = TRUE;
    }
    WdfWaitLockRelease(Control->Lock);

    if (!found) {
        WdfRequestSetInformation(Request, 0);
        return STATUS_SUCCESS;
    }
    length = COROOM_VHID_OUTPUT_HEADER_SIZE + (size_t)entry.Header.Length;
    RtlCopyMemory(buffer, &entry.Header, COROOM_VHID_OUTPUT_HEADER_SIZE);
    RtlCopyMemory((UCHAR *)buffer + COROOM_VHID_OUTPUT_HEADER_SIZE, entry.Data,
                  entry.Header.Length);
    WdfRequestSetInformation(Request, (ULONG_PTR)length);
    return STATUS_SUCCESS;
}

VOID
CoroomEvtControlIoctl(
    _In_ WDFQUEUE Queue,
    _In_ WDFREQUEST Request,
    _In_ size_t OutputBufferLength,
    _In_ size_t InputBufferLength,
    _In_ ULONG IoControlCode)
{
    PCOROOM_CONTROL_CONTEXT control =
        CoroomGetDeviceContext(WdfIoQueueGetDevice(Queue))->Control;
    COROOM_VHID_INFO info;
    UCHAR i;
    NTSTATUS status;

    UNREFERENCED_PARAMETER(OutputBufferLength);
    UNREFERENCED_PARAMETER(InputBufferLength);

    switch (IoControlCode) {
    case COROOM_VHID_IOCTL_GET_INFO:
        RtlZeroMemory(&info, sizeof(info));
        info.ProtocolVersion = COROOM_VHID_PROTOCOL_VERSION;
        info.Kind = COROOM_VHID_KIND_CONTROL;
        info.Slot = COROOM_VHID_MAX_PADS;
        (VOID)WdfWaitLockAcquire(control->Lock, NULL);
        for (i = 0; i < COROOM_VHID_MAX_PADS; i++) {
            info.Active = (UCHAR)(info.Active + (control->Pads[i].Live ? 1 : 0));
        }
        WdfWaitLockRelease(control->Lock);
        status = CoroomCompleteWithBytes(Request, &info, sizeof(info));
        break;
    case COROOM_VHID_IOCTL_CREATE:
        status = CoroomCreatePad(control, Request);
        break;
    case COROOM_VHID_IOCTL_DESTROY:
        status = CoroomDestroyRequest(control, Request);
        break;
    case COROOM_VHID_IOCTL_INPUT:
        status = CoroomInput(control, Request);
        break;
    case COROOM_VHID_IOCTL_TAKE_OUTPUT:
        status = CoroomTakeOutput(control, Request);
        break;
    default:
        status = STATUS_INVALID_DEVICE_REQUEST;
        break;
    }
    WdfRequestComplete(Request, status);
}

VOID
CoroomEvtControlWatchdog(
    _In_ WDFTIMER Timer)
{
    PCOROOM_CONTROL_CONTEXT control =
        CoroomGetDeviceContext((WDFDEVICE)WdfTimerGetParentObject(Timer))->Control;
    ULONGLONG now = GetTickCount64();
    UCHAR i;

    (VOID)WdfWaitLockAcquire(control->Lock, NULL);
    for (i = 0; i < COROOM_VHID_MAX_PADS; i++) {
        PCOROOM_PAD pad = &control->Pads[i];

        if (pad->Live && pad->NeutralLength > 0 && !pad->Resting &&
            now - pad->LastInputTick >= COROOM_VHID_WATCHDOG_MS) {
            pad->Resting = TRUE;
            (VOID)CoroomSubmitLocked(pad, pad->Neutral, pad->NeutralLength);
        }
    }
    WdfWaitLockRelease(control->Lock);
}
