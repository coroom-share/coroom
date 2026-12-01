#include "driver.h"

NTSTATUS
CoroomCompleteWithBytes(
    _In_ WDFREQUEST Request,
    _In_reads_bytes_(Length) const VOID *Source,
    _In_ size_t Length)
{
    PVOID buffer;
    size_t bufferLength;
    NTSTATUS status;

    status = WdfRequestRetrieveOutputBuffer(Request, Length, &buffer, &bufferLength);
    if (!NT_SUCCESS(status)) {
        return status;
    }
    RtlCopyMemory(buffer, Source, Length);
    WdfRequestSetInformation(Request, (ULONG_PTR)Length);
    return STATUS_SUCCESS;
}

USHORT
CoroomReadU16(
    _In_reads_bytes_(2) const UCHAR *Bytes)
{
    return (USHORT)((USHORT)Bytes[0] | (USHORT)((USHORT)Bytes[1] << 8));
}

VOID
CoroomWriteU16(
    _Out_writes_bytes_(2) UCHAR *Bytes,
    _In_ USHORT Value)
{
    Bytes[0] = (UCHAR)(Value & 0xFF);
    Bytes[1] = (UCHAR)(Value >> 8);
}

VOID
CoroomWriteU32(
    _Out_writes_bytes_(4) UCHAR *Bytes,
    _In_ ULONG Value)
{
    Bytes[0] = (UCHAR)(Value & 0xFF);
    Bytes[1] = (UCHAR)((Value >> 8) & 0xFF);
    Bytes[2] = (UCHAR)((Value >> 16) & 0xFF);
    Bytes[3] = (UCHAR)(Value >> 24);
}
