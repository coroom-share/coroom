#include "driver.h"

static NTSTATUS
CoroomPushOutput(
    _In_ PCOROOM_PAD Pad,
    _In_ UCHAR Type,
    _In_ PHID_XFER_PACKET Packet)
{
    PCOROOM_CONTROL_CONTEXT control = Pad->Control;
    COROOM_OUTPUT_ENTRY *entry;
    ULONG index;
    USHORT length;

    if (Packet == NULL || (Packet->reportBuffer == NULL && Packet->reportBufferLen > 0) ||
        Packet->reportBufferLen > COROOM_VHID_MAX_REPORT) {
        return STATUS_INVALID_PARAMETER;
    }
    length = (USHORT)Packet->reportBufferLen;

    (VOID)WdfWaitLockAcquire(control->Lock, NULL);
    if (!Pad->Live) {
        WdfWaitLockRelease(control->Lock);
        return STATUS_DEVICE_NOT_CONNECTED;
    }
    if (control->OutputCount == COROOM_VHID_MAX_OUTPUTS) {
        control->OutputHead = (control->OutputHead + 1) % COROOM_VHID_MAX_OUTPUTS;
        control->OutputCount--;
    }
    index = (control->OutputHead + control->OutputCount) % COROOM_VHID_MAX_OUTPUTS;
    entry = &control->Outputs[index];
    RtlZeroMemory(&entry->Header, sizeof(entry->Header));
    entry->Header.Pad = Pad->Number;
    entry->Header.Type = Type;
    entry->Header.ReportId = Packet->reportId;
    entry->Header.Length = length;
    if (length > 0) {
        RtlCopyMemory(entry->Data, Packet->reportBuffer, length);
    }
    control->OutputCount++;
    WdfWaitLockRelease(control->Lock);
    return STATUS_SUCCESS;
}

VOID
CoroomEvtVhfWriteReport(
    _In_ PVOID VhfClientContext,
    _In_ VHFOPERATIONHANDLE VhfOperationHandle,
    _In_opt_ PVOID VhfOperationContext,
    _In_ PHID_XFER_PACKET HidTransferPacket)
{
    UNREFERENCED_PARAMETER(VhfOperationContext);
    VhfAsyncOperationComplete(VhfOperationHandle,
                              CoroomPushOutput((PCOROOM_PAD)VhfClientContext,
                                               COROOM_VHID_OUTPUT_REPORT, HidTransferPacket));
}

VOID
CoroomEvtVhfSetFeature(
    _In_ PVOID VhfClientContext,
    _In_ VHFOPERATIONHANDLE VhfOperationHandle,
    _In_opt_ PVOID VhfOperationContext,
    _In_ PHID_XFER_PACKET HidTransferPacket)
{
    UNREFERENCED_PARAMETER(VhfOperationContext);
    VhfAsyncOperationComplete(VhfOperationHandle,
                              CoroomPushOutput((PCOROOM_PAD)VhfClientContext,
                                               COROOM_VHID_OUTPUT_FEATURE, HidTransferPacket));
}

VOID
CoroomEvtVhfGetFeature(
    _In_ PVOID VhfClientContext,
    _In_ VHFOPERATIONHANDLE VhfOperationHandle,
    _In_opt_ PVOID VhfOperationContext,
    _In_ PHID_XFER_PACKET HidTransferPacket)
{
    PCOROOM_PAD pad = (PCOROOM_PAD)VhfClientContext;
    PCOROOM_CONTROL_CONTEXT control = pad->Control;
    NTSTATUS status = STATUS_NOT_SUPPORTED;
    ULONG at = 0;
    UCHAR id;
    UNREFERENCED_PARAMETER(VhfOperationContext);

    if (HidTransferPacket == NULL || HidTransferPacket->reportBuffer == NULL) {
        VhfAsyncOperationComplete(VhfOperationHandle, STATUS_INVALID_PARAMETER);
        return;
    }
    id = HidTransferPacket->reportId;
    if (id == 0 && HidTransferPacket->reportBufferLen > 0) {
        id = HidTransferPacket->reportBuffer[0];
    }

    (VOID)WdfWaitLockAcquire(control->Lock, NULL);
    while (pad->Live && pad->Features != NULL && at + 2 <= pad->FeaturesLength) {
        USHORT size = CoroomReadU16(pad->Features + at);
        const UCHAR *report = pad->Features + at + 2;

        if (report[0] == id) {
            if (HidTransferPacket->reportBufferLen < size) {
                status = STATUS_BUFFER_TOO_SMALL;
            } else {
                RtlZeroMemory(HidTransferPacket->reportBuffer,
                              HidTransferPacket->reportBufferLen);
                RtlCopyMemory(HidTransferPacket->reportBuffer, report, size);
                status = STATUS_SUCCESS;
            }
            break;
        }
        at += 2u + size;
    }
    WdfWaitLockRelease(control->Lock);
    VhfAsyncOperationComplete(VhfOperationHandle, status);
}

VOID
CoroomEvtVhfGetInputReport(
    _In_ PVOID VhfClientContext,
    _In_ VHFOPERATIONHANDLE VhfOperationHandle,
    _In_opt_ PVOID VhfOperationContext,
    _In_ PHID_XFER_PACKET HidTransferPacket)
{
    PCOROOM_PAD pad = (PCOROOM_PAD)VhfClientContext;
    PCOROOM_CONTROL_CONTEXT control = pad->Control;
    NTSTATUS status = STATUS_NOT_SUPPORTED;
    UNREFERENCED_PARAMETER(VhfOperationContext);

    if (HidTransferPacket == NULL || HidTransferPacket->reportBuffer == NULL) {
        VhfAsyncOperationComplete(VhfOperationHandle, STATUS_INVALID_PARAMETER);
        return;
    }
    (VOID)WdfWaitLockAcquire(control->Lock, NULL);
    if (pad->Live && pad->LastInputLength > 0 &&
        (!pad->Numbered || pad->LastInput[0] == HidTransferPacket->reportId)) {
        ULONG lead = (!pad->Numbered &&
                      HidTransferPacket->reportBufferLen > pad->LastInputLength) ? 1 : 0;

        if (HidTransferPacket->reportBufferLen < pad->LastInputLength + lead) {
            status = STATUS_BUFFER_TOO_SMALL;
        } else {
            RtlZeroMemory(HidTransferPacket->reportBuffer, HidTransferPacket->reportBufferLen);
            RtlCopyMemory(HidTransferPacket->reportBuffer + lead, pad->LastInput,
                          pad->LastInputLength);
            status = STATUS_SUCCESS;
        }
    }
    WdfWaitLockRelease(control->Lock);
    VhfAsyncOperationComplete(VhfOperationHandle, status);
}
