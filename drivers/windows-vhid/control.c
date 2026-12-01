#include "driver.h"

NTSTATUS
CoroomAddControl(
    _In_ WDFDEVICE Device,
    _In_ PCOROOM_DEVICE_CONTEXT Context)
{
    WDF_OBJECT_ATTRIBUTES attributes;
    WDF_IO_QUEUE_CONFIG queueConfig;
    WDF_TIMER_CONFIG timerConfig;
    PCOROOM_CONTROL_CONTEXT control;
    UCHAR i;
    NTSTATUS status;

    control = (PCOROOM_CONTROL_CONTEXT)malloc(sizeof(*control));
    if (control == NULL) {
        return STATUS_INSUFFICIENT_RESOURCES;
    }
    RtlZeroMemory(control, sizeof(*control));
    control->Device = Device;
    for (i = 0; i < COROOM_VHID_MAX_PADS; i++) {
        control->Pads[i].Control = control;
        control->Pads[i].Number = i;
    }
    Context->Control = control;

    WDF_OBJECT_ATTRIBUTES_INIT(&attributes);
    attributes.ParentObject = Device;
    status = WdfWaitLockCreate(&attributes, &control->Lock);
    if (!NT_SUCCESS(status)) {
        return status;
    }

    WDF_IO_QUEUE_CONFIG_INIT_DEFAULT_QUEUE(&queueConfig, WdfIoQueueDispatchSequential);
    queueConfig.EvtIoDeviceControl = CoroomEvtControlIoctl;
    status = WdfIoQueueCreate(Device, &queueConfig, WDF_NO_OBJECT_ATTRIBUTES, WDF_NO_HANDLE);
    if (!NT_SUCCESS(status)) {
        return status;
    }

    WDF_TIMER_CONFIG_INIT_PERIODIC(&timerConfig, CoroomEvtControlWatchdog,
                                   COROOM_WATCHDOG_PERIOD_MS);
    timerConfig.AutomaticSerialization = FALSE;
    WDF_OBJECT_ATTRIBUTES_INIT(&attributes);
    attributes.ParentObject = Device;
    return WdfTimerCreate(&timerConfig, &attributes, &control->Watchdog);
}

VOID
CoroomDestroyPad(
    _In_ PCOROOM_PAD Pad)
{
    PCOROOM_CONTROL_CONTEXT control = Pad->Control;
    VHFHANDLE vhf;
    WDFIOTARGET target;
    UCHAR *descriptor;
    UCHAR *features;

    (VOID)WdfWaitLockAcquire(control->Lock, NULL);
    Pad->Live = FALSE;
    vhf = Pad->Vhf;
    Pad->Vhf = NULL;
    target = Pad->Target;
    Pad->Target = NULL;
    WdfWaitLockRelease(control->Lock);

    if (vhf != NULL) {
        VhfDelete(vhf, TRUE);
    }
    if (target != NULL) {
        WdfObjectDelete(target);
    }

    (VOID)WdfWaitLockAcquire(control->Lock, NULL);
    descriptor = Pad->Descriptor;
    Pad->Descriptor = NULL;
    Pad->DescriptorLength = 0;
    features = Pad->Features;
    Pad->Features = NULL;
    Pad->FeaturesLength = 0;
    Pad->NeutralLength = 0;
    Pad->LastInputLength = 0;
    WdfWaitLockRelease(control->Lock);
    free(descriptor);
    free(features);
}

VOID
CoroomDestroyAllPads(
    _In_ PCOROOM_CONTROL_CONTEXT Control)
{
    UCHAR i;

    for (i = 0; i < COROOM_VHID_MAX_PADS; i++) {
        CoroomDestroyPad(&Control->Pads[i]);
    }
}

BOOLEAN
CoroomFeaturesAreValid(
    _In_reads_bytes_(Length) const UCHAR *Features,
    _In_ USHORT Length)
{
    ULONG at = 0;
    ULONG count = 0;

    while (at < Length) {
        USHORT size;

        if (at + 2 > Length || ++count > COROOM_VHID_MAX_FEATURES) {
            return FALSE;
        }
        size = CoroomReadU16(Features + at);
        if (size == 0 || size > COROOM_VHID_MAX_REPORT || at + 2 + size > Length) {
            return FALSE;
        }
        at += 2u + size;
    }
    return TRUE;
}

BOOLEAN
CoroomDescriptorHasReportIds(
    _In_reads_bytes_(Length) const UCHAR *Descriptor,
    _In_ USHORT Length)
{
    USHORT at = 0;

    while (at < Length) {
        UCHAR prefix = Descriptor[at];
        USHORT size;

        if (prefix == 0xFE) {
            if ((ULONG)at + 2 >= Length) {
                return FALSE;
            }
            at = (USHORT)(at + 3 + Descriptor[at + 1]);
            continue;
        }
        size = (USHORT)((prefix & 0x03) == 3 ? 4 : (prefix & 0x03));
        if ((prefix & 0xFC) == 0x84) {
            return TRUE;
        }
        at = (USHORT)(at + 1 + size);
    }
    return FALSE;
}
