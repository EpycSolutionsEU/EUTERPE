// EUTERPE virtual audio device - WaveRT stream miniport.
#pragma once

#include "common.h"
#include "adapter.h"

class CMiniportWaveRT;

// A single WaveRT stream instance.
//
// The virtual device has no real audio hardware, so a playback stream renders
// silence and a capture stream produces silence. The position reported to the
// audio engine advances with wall-clock time, which is what keeps the engine's
// streaming buffer moving and the endpoint usable.
class CMiniportWaveRTStream :
    public IMiniportWaveRTStream,
    public CEuterpeUnknown
{
public:
    CMiniportWaveRTStream(PUNKNOWN pUnknownOuter);
    ~CMiniportWaveRTStream();

    EUTERPE_DECLARE_STD_UNKNOWN();

    // IMiniportWaveRTStream
    IMP_IMiniportWaveRTStream;

    NTSTATUS Init
    (
        _In_ CMiniportWaveRT *  Miniport,
        _In_ PPORTWAVERTSTREAM  PortStream,
        _In_ ULONG              Pin,
        _In_ BOOLEAN            Capture,
        _In_ PKSDATAFORMAT      DataFormat
    );

private:
    // Advances the playback/write position according to the elapsed time.
    void UpdatePosition(_In_ LARGE_INTEGER CurrentTime);

    CMiniportWaveRT *m_pMiniport;
    PPORTWAVERTSTREAM m_pPortStream;
    ULONG             m_ulPin;
    BOOLEAN           m_bCapture;
    KSSTATE           m_KsState;
    KSPIN_LOCK        m_PositionSpinLock;

    PMDL              m_pDmaBufferMdl;
    PBYTE             m_pDmaBuffer;
    ULONG             m_ulDmaBufferSize;
    ULONG             m_ulDmaMovementRate;   // Average bytes per second.
    ULONG             m_ulBlockAlign;        // Frame size of the stream format.

    ULONGLONG         m_ullPlayPosition;
    ULONGLONG         m_ullWritePosition;
    ULONGLONG         m_ullLinearPosition;
    ULONGLONG         m_ullPresentationPosition;

    LARGE_INTEGER     m_ullPerformanceCounterFrequency;
    ULONGLONG         m_ullDmaTimeStamp;
    ULONGLONG         m_ullElapsedTimeCarryForward;
    ULONGLONG         m_ullByteDisplacementCarryForward;
};
