// EUTERPE virtual audio device - WaveRT stream miniport implementation.
//
// There is no audio hardware behind the virtual device: a playback stream
// renders silence and a capture stream returns silence. What keeps the endpoint
// usable is the position. It advances by the number of bytes the stream format
// would have moved in the elapsed wall-clock time, so the audio engine's
// streaming buffer keeps cycling exactly as it would with real hardware. The
// driver holds no timer and no DPC: every position update happens on demand
// from GetPosition.

#include "common.h"
#include "adapter.h"
#include "minwavertstream.h"
#include "minwavert.h"

//---------------------------------------------------------------------------
// Lifetime.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
CMiniportWaveRTStream::CMiniportWaveRTStream(PUNKNOWN pUnknownOuter)
    : CEuterpeUnknown(pUnknownOuter),
      m_pMiniport(NULL),
      m_pPortStream(NULL),
      m_ulPin(0),
      m_bCapture(FALSE),
      m_KsState(KSSTATE_STOP),
      m_pDmaBufferMdl(NULL),
      m_pDmaBuffer(NULL),
      m_ulDmaBufferSize(0),
      m_ulDmaMovementRate(0),
      m_ulBlockAlign(0),
      m_ullPlayPosition(0),
      m_ullWritePosition(0),
      m_ullLinearPosition(0),
      m_ullPresentationPosition(0),
      m_ullDmaTimeStamp(0),
      m_ullElapsedTimeCarryForward(0),
      m_ullByteDisplacementCarryForward(0)
{
    PAGED_CODE();

    m_ullPerformanceCounterFrequency.QuadPart = 0;
    KeInitializeSpinLock(&m_PositionSpinLock);
}

#pragma code_seg("PAGE")
CMiniportWaveRTStream::~CMiniportWaveRTStream()
{
    PAGED_CODE();

    // PortCls releases the streaming buffer before the stream is destroyed, so
    // only the miniport back reference has to be dropped here.
    if (m_pMiniport != NULL)
    {
        m_pMiniport->StreamClosed();
        m_pMiniport->Release();
        m_pMiniport = NULL;
    }
}

#pragma code_seg("PAGE")
NTSTATUS
CMiniportWaveRTStream::Init
(
    _In_ CMiniportWaveRT *  Miniport,
    _In_ PPORTWAVERTSTREAM  PortStream,
    _In_ ULONG              Pin,
    _In_ BOOLEAN            Capture,
    _In_ PKSDATAFORMAT      DataFormat
)
{
    PAGED_CODE();

    if ((Miniport == NULL) || (PortStream == NULL) || (DataFormat == NULL))
    {
        return STATUS_INVALID_PARAMETER;
    }

    // The streaming pin advertises the WAVEFORMATEX specifier, so the format is
    // a KSDATAFORMAT followed by a WAVEFORMATEX. A WAVEFORMATEXTENSIBLE shares
    // the same leading members, so this cast covers both.
    PKSDATAFORMAT_WAVEFORMATEX pWfEx =
        reinterpret_cast<PKSDATAFORMAT_WAVEFORMATEX>(DataFormat);

    if (pWfEx->WaveFormatEx.nBlockAlign == 0)
    {
        return STATUS_INVALID_PARAMETER;
    }

    m_pMiniport = Miniport;
    m_pMiniport->AddRef();

    m_pPortStream = PortStream;
    m_ulPin = Pin;
    m_bCapture = Capture;
    m_KsState = KSSTATE_STOP;

    m_ulBlockAlign = pWfEx->WaveFormatEx.nBlockAlign;
    m_ulDmaMovementRate = pWfEx->WaveFormatEx.nAvgBytesPerSec;

    KeInitializeSpinLock(&m_PositionSpinLock);

    m_ullPlayPosition = 0;
    m_ullWritePosition = 0;
    m_ullLinearPosition = 0;
    m_ullPresentationPosition = 0;
    m_ullDmaTimeStamp = 0;
    m_ullElapsedTimeCarryForward = 0;
    m_ullByteDisplacementCarryForward = 0;

    return STATUS_SUCCESS;
}

//---------------------------------------------------------------------------
// IMiniportWaveRTStream.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRTStream::SetFormat(_In_ PKSDATAFORMAT DataFormat)
{
    UNREFERENCED_PARAMETER(DataFormat);

    PAGED_CODE();

    // The format is fixed when the stream is created and cannot be changed.
    return STATUS_NOT_SUPPORTED;
}

#pragma code_seg()
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRTStream::SetState(_In_ KSSTATE State)
{
    NTSTATUS ntStatus = STATUS_SUCCESS;

    switch (State)
    {
    case KSSTATE_STOP:
        {
            KIRQL oldIrql;
            KeAcquireSpinLock(&m_PositionSpinLock, &oldIrql);
            m_ullPlayPosition = 0;
            m_ullWritePosition = 0;
            m_ullLinearPosition = 0;
            m_ullPresentationPosition = 0;
            m_ullDmaTimeStamp = 0;
            m_ullElapsedTimeCarryForward = 0;
            m_ullByteDisplacementCarryForward = 0;
            KeReleaseSpinLock(&m_PositionSpinLock, oldIrql);
        }
        break;

    case KSSTATE_ACQUIRE:
        // The device owns no hardware resources, so there is nothing to
        // acquire here.
        break;

    case KSSTATE_PAUSE:
        // Pull the position up to the pause instant before time stops.
        if (m_KsState == KSSTATE_RUN)
        {
            KIRQL oldIrql;
            LARGE_INTEGER ilQPC = KeQueryPerformanceCounter(NULL);
            KeAcquireSpinLock(&m_PositionSpinLock, &oldIrql);
            UpdatePosition(ilQPC);
            KeReleaseSpinLock(&m_PositionSpinLock, oldIrql);
        }
        break;

    case KSSTATE_RUN:
        {
            // Anchor the position clock to now. The frequency is a constant of
            // the machine but is captured here to mirror the hardware model.
            LARGE_INTEGER ullPerfCounterTemp =
                KeQueryPerformanceCounter(&m_ullPerformanceCounterFrequency);
            m_ullDmaTimeStamp =
                KSCONVERT_PERFORMANCE_TIME(m_ullPerformanceCounterFrequency.QuadPart,
                                           ullPerfCounterTemp);
        }
        break;
    }

    m_KsState = State;

    return ntStatus;
}

#pragma code_seg()
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRTStream::GetPosition(_Out_ PKSAUDIO_POSITION Position)
{
    if (Position == NULL)
    {
        return STATUS_INVALID_PARAMETER;
    }

    KIRQL oldIrql;
    KeAcquireSpinLock(&m_PositionSpinLock, &oldIrql);

    if (m_KsState == KSSTATE_RUN)
    {
        LARGE_INTEGER ilQPC = KeQueryPerformanceCounter(NULL);
        UpdatePosition(ilQPC);
    }

    Position->PlayOffset = m_ullPlayPosition;
    Position->WriteOffset = m_ullWritePosition;

    KeReleaseSpinLock(&m_PositionSpinLock, oldIrql);

    return STATUS_SUCCESS;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRTStream::AllocateAudioBuffer
(
    _In_  ULONG                RequestedSize,
    _Out_ PMDL *               AudioBufferMdl,
    _Out_ ULONG *              ActualSize,
    _Out_ ULONG *              OffsetFromFirstPage,
    _Out_ MEMORY_CACHING_TYPE *CacheType
)
{
    PAGED_CODE();

    if ((AudioBufferMdl == NULL) || (ActualSize == NULL) ||
        (OffsetFromFirstPage == NULL) || (CacheType == NULL))
    {
        return STATUS_INVALID_PARAMETER;
    }

    if ((RequestedSize == 0) || (RequestedSize < m_ulBlockAlign))
    {
        return STATUS_UNSUCCESSFUL;
    }

    // The engine must receive whole frames, and the buffer must stay within the
    // range this driver advertises.
    RequestedSize -= RequestedSize % m_ulBlockAlign;
    if (RequestedSize > EUTERPE_MAX_BUFFER_SIZE)
    {
        RequestedSize = EUTERPE_MAX_BUFFER_SIZE -
                        (EUTERPE_MAX_BUFFER_SIZE % m_ulBlockAlign);
    }

    PHYSICAL_ADDRESS highAddress;
    highAddress.QuadPart = MAXULONG;

    PMDL pBufferMdl = m_pPortStream->AllocatePagesForMdl(highAddress, RequestedSize);
    if (pBufferMdl == NULL)
    {
        return STATUS_UNSUCCESSFUL;
    }

    // The device never touches the samples, but the engine places them in this
    // buffer, so keep a software mapping to satisfy the WaveRT contract.
    m_pDmaBuffer = reinterpret_cast<PBYTE>(
        m_pPortStream->MapAllocatedPages(pBufferMdl, MmCached));
    if (m_pDmaBuffer == NULL)
    {
        m_pPortStream->FreePagesFromMdl(pBufferMdl);
        return STATUS_UNSUCCESSFUL;
    }

    m_pDmaBufferMdl = pBufferMdl;
    m_ulDmaBufferSize = RequestedSize;

    *AudioBufferMdl = pBufferMdl;
    *ActualSize = RequestedSize;
    *OffsetFromFirstPage = 0;
    *CacheType = MmCached;

    return STATUS_SUCCESS;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(VOID)
CMiniportWaveRTStream::FreeAudioBuffer
(
    _In_opt_ PMDL AudioBufferMdl,
    _In_     ULONG BufferSize
)
{
    UNREFERENCED_PARAMETER(BufferSize);

    PAGED_CODE();

    if (AudioBufferMdl != NULL)
    {
        if (m_pDmaBuffer != NULL)
        {
            m_pPortStream->UnmapAllocatedPages(m_pDmaBuffer, AudioBufferMdl);
            m_pDmaBuffer = NULL;
        }

        m_pPortStream->FreePagesFromMdl(AudioBufferMdl);
    }

    if (m_pDmaBufferMdl == AudioBufferMdl)
    {
        m_pDmaBufferMdl = NULL;
    }

    m_ulDmaBufferSize = 0;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(VOID)
CMiniportWaveRTStream::GetHWLatency(_Out_ PKSRTAUDIO_HWLATENCY Latency)
{
    PAGED_CODE();

    ASSERT(Latency);

    // The virtual device adds no latency of its own.
    Latency->FifoSize = 0;
    Latency->ChipsetDelay = 0;
    Latency->CodecDelay = 0;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRTStream::GetPositionRegister(_Out_ PKSRTAUDIO_HWREGISTER Register)
{
    UNREFERENCED_PARAMETER(Register);

    PAGED_CODE();

    // No memory-mapped position register exists.
    return STATUS_NOT_IMPLEMENTED;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRTStream::GetClockRegister(_Out_ PKSRTAUDIO_HWREGISTER Register)
{
    UNREFERENCED_PARAMETER(Register);

    PAGED_CODE();

    // No memory-mapped clock register exists.
    return STATUS_NOT_IMPLEMENTED;
}

//---------------------------------------------------------------------------
// Position tracking and unknown.
//---------------------------------------------------------------------------

#pragma code_seg()
VOID
CMiniportWaveRTStream::UpdatePosition(_In_ LARGE_INTEGER CurrentTime)
{
    // Convert the performance counter reading to 100 ns units.
    LONGLONG hnsCurrentTime =
        KSCONVERT_PERFORMANCE_TIME(m_ullPerformanceCounterFrequency.QuadPart,
                                   CurrentTime.QuadPart);

    // Elapsed time in milliseconds since the previous update, carrying the
    // sub-millisecond remainder forward so the position never drifts.
    ULONG timeElapsedInMS =
        (ULONG)((hnsCurrentTime - m_ullDmaTimeStamp + m_ullElapsedTimeCarryForward) / 10000);
    m_ullElapsedTimeCarryForward =
        (hnsCurrentTime - m_ullDmaTimeStamp + m_ullElapsedTimeCarryForward) % 10000;

    // Bytes the stream would have moved in that time. m_ulDmaMovementRate is an
    // average in bytes per second, hence the division by 1000. The remainder is
    // carried forward so no bytes are lost to rounding.
    ULONG byteDisplacement =
        ((m_ulDmaMovementRate * timeElapsedInMS) + m_ullByteDisplacementCarryForward) / 1000;
    m_ullByteDisplacementCarryForward =
        ((m_ulDmaMovementRate * timeElapsedInMS) + m_ullByteDisplacementCarryForward) % 1000;

    m_ullPresentationPosition += byteDisplacement;

    if (m_ulDmaBufferSize > 0)
    {
        m_ullPlayPosition = m_ullWritePosition =
            (m_ullWritePosition + byteDisplacement) % m_ulDmaBufferSize;
    }

    m_ullLinearPosition += byteDisplacement;

    m_ullDmaTimeStamp = hnsCurrentTime;
}

#pragma code_seg()
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRTStream::NonDelegatingQueryInterface(REFIID Interface, PVOID * Object)
{
    ASSERT(Object);

    if (IsEqualGUIDAligned(Interface, IID_IUnknown))
    {
        *Object = PVOID(PUNKNOWN(PMINIPORTWAVERTSTREAM(this)));
    }
    else if (IsEqualGUIDAligned(Interface, IID_IMiniportWaveRTStream))
    {
        *Object = PVOID(PMINIPORTWAVERTSTREAM(this));
    }
    else
    {
        *Object = NULL;
    }

    if (*Object)
    {
        PUNKNOWN(*Object)->AddRef();
        return STATUS_SUCCESS;
    }

    return STATUS_INVALID_PARAMETER;
}
