#include "driver.h"

static const GUID CoroomContainerBase = {
    0x9a4e3c55, 0x0b5f, 0x4f0c, {0x8f, 0x6d, 0x6c, 0x7a, 0x3e, 0x1b, 0x2d, 0x00}};

NTSTATUS
CoroomCreatePad(
    _In_ PCOROOM_CONTROL_CONTEXT Control,
    _In_ WDFREQUEST Request)
{
    COROOM_VHID_CREATE header;
    WDF_OBJECT_ATTRIBUTES attributes;
    WDF_IO_TARGET_OPEN_PARAMS openParams;
    VHF_CONFIG config;
    PCOROOM_PAD pad;
    PVOID input;
    size_t inputLength;
    const UCHAR *data;
    UCHAR *descriptor = NULL;
    UCHAR *features = NULL;
    WDFIOTARGET target = NULL;
    VHFHANDLE vhf = NULL;
    GUID container;
    NTSTATUS status;

    status = WdfRequestRetrieveInputBuffer(Request, sizeof(header), &input, &inputLength);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    RtlCopyMemory(&header, input, sizeof(header));
    if (header.Pad >= COROOM_VHID_MAX_PADS || header.DescriptorLength == 0 ||
        header.DescriptorLength > COROOM_VHID_MAX_DESCRIPTOR ||
        header.NeutralLength > COROOM_VHID_MAX_REPORT ||
        header.FeaturesLength >
            COROOM_VHID_MAX_FEATURE_BYTES + 2 * COROOM_VHID_MAX_FEATURES ||
        inputLength != sizeof(header) + (size_t)header.DescriptorLength +
                           header.NeutralLength + header.FeaturesLength) {
        return STATUS_INVALID_PARAMETER;
    }
    data = (const UCHAR *)input + sizeof(header);

    descriptor = (UCHAR *)malloc(header.DescriptorLength);
    if (descriptor == NULL) {
        return STATUS_INSUFFICIENT_RESOURCES;
    }
    RtlCopyMemory(descriptor, data, header.DescriptorLength);
    if (header.FeaturesLength > 0) {
        features = (UCHAR *)malloc(header.FeaturesLength);
        if (features == NULL) {
            free(descriptor);
            return STATUS_INSUFFICIENT_RESOURCES;
        }
        RtlCopyMemory(features, data + header.DescriptorLength + header.NeutralLength,
                      header.FeaturesLength);
        if (!CoroomFeaturesAreValid(features, header.FeaturesLength)) {
            free(features);
            free(descriptor);
            return STATUS_INVALID_PARAMETER;
        }
    }

    pad = &Control->Pads[header.Pad];
    CoroomDestroyPad(pad);

    WDF_OBJECT_ATTRIBUTES_INIT(&attributes);
    attributes.ParentObject = Control->Device;
    status = WdfIoTargetCreate(Control->Device, &attributes, &target);
    if (!NT_SUCCESS(status)) {
        goto fail;
    }
    WDF_IO_TARGET_OPEN_PARAMS_INIT_OPEN_BY_FILE(&openParams, NULL);
    status = WdfIoTargetOpen(target, &openParams);
    if (!NT_SUCCESS(status)) {
        goto fail;
    }

    (VOID)WdfWaitLockAcquire(Control->Lock, NULL);
    pad->Descriptor = descriptor;
    pad->DescriptorLength = header.DescriptorLength;
    pad->Numbered = CoroomDescriptorHasReportIds(descriptor, header.DescriptorLength);
    pad->Features = features;
    pad->FeaturesLength = header.FeaturesLength;
    RtlCopyMemory(pad->Neutral, data + header.DescriptorLength, header.NeutralLength);
    pad->NeutralLength = header.NeutralLength;
    pad->LastInputLength = 0;
    pad->LastInputTick = GetTickCount64();
    pad->Resting = FALSE;
    pad->Target = target;
    pad->Live = TRUE;
    WdfWaitLockRelease(Control->Lock);
    descriptor = NULL;
    features = NULL;
    target = NULL;

    container = CoroomContainerBase;
    container.Data4[7] = header.Pad;

    VHF_CONFIG_INIT(&config, WdfIoTargetWdmGetTargetFileHandle(pad->Target),
                    pad->DescriptorLength, pad->Descriptor);
    config.VhfClientContext = pad;
    config.VendorID = header.VendorId;
    config.ProductID = header.ProductId;
    config.VersionNumber = header.VersionNumber;
    config.ContainerID = container;
    config.EvtVhfAsyncOperationGetFeature = CoroomEvtVhfGetFeature;
    config.EvtVhfAsyncOperationSetFeature = CoroomEvtVhfSetFeature;
    config.EvtVhfAsyncOperationWriteReport = CoroomEvtVhfWriteReport;
    config.EvtVhfAsyncOperationGetInputReport = CoroomEvtVhfGetInputReport;

    status = VhfCreate(&config, &vhf);
    if (!NT_SUCCESS(status)) {
        CoroomDestroyPad(pad);
        return status;
    }
    (VOID)WdfWaitLockAcquire(Control->Lock, NULL);
    pad->Vhf = vhf;
    WdfWaitLockRelease(Control->Lock);

    status = VhfStart(vhf);
    if (!NT_SUCCESS(status)) {
        CoroomDestroyPad(pad);
        return status;
    }
    return STATUS_SUCCESS;

fail:
    if (target != NULL) {
        WdfObjectDelete(target);
    }
    free(features);
    free(descriptor);
    return status;
}

NTSTATUS
CoroomDestroyRequest(
    _In_ PCOROOM_CONTROL_CONTEXT Control,
    _In_ WDFREQUEST Request)
{
    PVOID input;
    size_t inputLength;
    UCHAR number;
    NTSTATUS status;

    status = WdfRequestRetrieveInputBuffer(Request, sizeof(UCHAR), &input, &inputLength);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    number = *(const UCHAR *)input;
    if (inputLength != sizeof(UCHAR) || number >= COROOM_VHID_MAX_PADS) {
        return STATUS_INVALID_PARAMETER;
    }
    CoroomDestroyPad(&Control->Pads[number]);
    return STATUS_SUCCESS;
}
