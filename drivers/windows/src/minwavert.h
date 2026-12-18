// EUTERPE virtual audio device - WaveRT wave miniport.
#pragma once

#include "common.h"
#include "adapter.h"
#include "minwavertstream.h"

// Factory used by the adapter to create a wave miniport. It matches
// PEUTERPE_CREATE_MINIPORT, with Capture selecting the render or capture
// direction.
NTSTATUS
CreateMiniportWaveRT
(
    _Out_     PUNKNOWN * Unknown,
    _In_      REFCLSID   RefClsId,
    _In_opt_  PUNKNOWN   UnknownOuter,
    _In_      POOL_FLAGS PoolFlags,
    _In_      PUNKNOWN   UnknownAdapter,
    _In_opt_  PVOID      DeviceContext,
    _In_      BOOLEAN    Capture
);

// WaveRT wave miniport. One instance drives either the render or the capture
// endpoint; m_bCapture selects which filter descriptor is reported.
class CMiniportWaveRT :
    public IMiniportWaveRT,
    public CEuterpeUnknown
{
public:
    CMiniportWaveRT(PUNKNOWN pUnknownOuter, BOOLEAN Capture);
    ~CMiniportWaveRT();

    EUTERPE_DECLARE_STD_UNKNOWN();

    // IMiniportWaveRT
    IMP_IMiniportWaveRT;

    // Stream lifetime bookkeeping, called from CMiniportWaveRTStream.
    NTSTATUS StreamCreated();
    void     StreamClosed();

private:
    // Descriptor of the filter reported through GetDescription.
    PPCFILTER_DESCRIPTOR m_pFilterDescriptor;
    BOOLEAN              m_bCapture;
    ULONG                m_ulStreams;
};
