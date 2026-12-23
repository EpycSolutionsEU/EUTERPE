// EUTERPE virtual audio device - topology miniport.
#pragma once

#include "common.h"
#include "adapter.h"

// Factory used by the adapter to create the topology miniport. It matches
// PEUTERPE_CREATE_MINIPORT; the topology filter itself is direction-agnostic,
// so the capture flag is accepted but unused.
NTSTATUS
CreateMiniportTopology
(
    _Out_     PUNKNOWN * Unknown,
    _In_      REFCLSID   RefClsId,
    _In_opt_  PUNKNOWN   UnknownOuter,
    _In_      POOL_FLAGS PoolFlags,
    _In_      PUNKNOWN   UnknownAdapter,
    _In_opt_  PVOID      DeviceContext,
    _In_      BOOLEAN    Capture
);

// Topology miniport. It exposes the four bridge pins that tie the render and
// capture wave filters to the speaker and microphone endpoints. There are no
// functional nodes: the device is a pure pass-through.
class CMiniportTopology :
    public IMiniportTopology,
    public CEuterpeUnknown
{
public:
    CMiniportTopology(PUNKNOWN pUnknownOuter);
    ~CMiniportTopology();

    EUTERPE_DECLARE_STD_UNKNOWN();

    // IMiniportTopology
    IMP_IMiniportTopology;
};
