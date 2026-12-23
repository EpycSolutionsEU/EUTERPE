// EUTERPE virtual audio device - topology miniport implementation.
//
// The topology filter is a pure pass-through. It provides the bridge pins that
// connect the render wave filter to the speaker endpoint and the capture wave
// filter to the microphone endpoint. The audio stack requires these physical
// connections to build a complete endpoint, but the virtual device has no
// volume, mute or other functional elements of its own.

#include "common.h"
#include "adapter.h"
#include "miniporttopology.h"

// Analog bridge range shared by every bridge pin.
static KSDATARANGE g_TopoBridgeDataRanges[] =
{
    {
        sizeof(KSDATARANGE),
        0,
        0,
        0,
        STATICGUIDOF(KSDATAFORMAT_TYPE_AUDIO),
        STATICGUIDOF(KSDATAFORMAT_SUBTYPE_ANALOG),
        STATICGUIDOF(KSDATAFORMAT_SPECIFIER_NONE)
    }
};

static PKSDATARANGE g_TopoBridgeDataRangePointers[] =
{
    &g_TopoBridgeDataRanges[0]
};

// Bridge pins. The order must match the pin ids in common.h; the render and
// capture pairs are wired together below.
static PCPIN_DESCRIPTOR g_TopoPins[] =
{
    // EUTERPE_TOPO_PIN_WAVEOUT_SOURCE - render source from the wave filter.
    {
        0, 0, 0, NULL,
        {
            0, NULL, 0, NULL,
            SIZEOF_ARRAY(g_TopoBridgeDataRangePointers), g_TopoBridgeDataRangePointers,
            KSPIN_DATAFLOW_IN, KSPIN_COMMUNICATION_NONE,
            &KSCATEGORY_AUDIO, NULL, 0
        }
    },
    // EUTERPE_TOPO_PIN_LINEOUT_DEST - speaker endpoint.
    {
        0, 0, 0, NULL,
        {
            0, NULL, 0, NULL,
            SIZEOF_ARRAY(g_TopoBridgeDataRangePointers), g_TopoBridgeDataRangePointers,
            KSPIN_DATAFLOW_OUT, KSPIN_COMMUNICATION_NONE,
            &KSNODETYPE_SPEAKER, NULL, 0
        }
    },
    // EUTERPE_TOPO_PIN_WAVEIN_SOURCE - capture source to the wave filter.
    {
        0, 0, 0, NULL,
        {
            0, NULL, 0, NULL,
            SIZEOF_ARRAY(g_TopoBridgeDataRangePointers), g_TopoBridgeDataRangePointers,
            KSPIN_DATAFLOW_OUT, KSPIN_COMMUNICATION_NONE,
            &KSCATEGORY_AUDIO, NULL, 0
        }
    },
    // EUTERPE_TOPO_PIN_LINEIN_DEST - microphone endpoint.
    {
        0, 0, 0, NULL,
        {
            0, NULL, 0, NULL,
            SIZEOF_ARRAY(g_TopoBridgeDataRangePointers), g_TopoBridgeDataRangePointers,
            KSPIN_DATAFLOW_IN, KSPIN_COMMUNICATION_NONE,
            &KSNODETYPE_MICROPHONE, NULL, 0
        }
    }
};

// Render path: wave source -> speaker. Capture path: microphone -> wave source.
static PCCONNECTION_DESCRIPTOR g_TopoConnections[] =
{
    {
        PCFILTER_NODE, EUTERPE_TOPO_PIN_WAVEOUT_SOURCE,
        PCFILTER_NODE, EUTERPE_TOPO_PIN_LINEOUT_DEST
    },
    {
        PCFILTER_NODE, EUTERPE_TOPO_PIN_LINEIN_DEST,
        PCFILTER_NODE, EUTERPE_TOPO_PIN_WAVEIN_SOURCE
    }
};

static PCFILTER_DESCRIPTOR g_TopoFilterDescriptor =
{
    0,
    NULL,
    sizeof(PCPIN_DESCRIPTOR),
    SIZEOF_ARRAY(g_TopoPins),
    g_TopoPins,
    sizeof(PCNODE_DESCRIPTOR),
    0,
    NULL,
    SIZEOF_ARRAY(g_TopoConnections),
    g_TopoConnections,
    0,
    NULL
};

//---------------------------------------------------------------------------
// Factory and lifetime.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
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
)
{
    UNREFERENCED_PARAMETER(RefClsId);
    UNREFERENCED_PARAMETER(UnknownAdapter);
    UNREFERENCED_PARAMETER(DeviceContext);
    UNREFERENCED_PARAMETER(Capture);

    PAGED_CODE();

    ASSERT(Unknown);

    CMiniportTopology *pMiniport =
        new (PoolFlags, EUTERPE_POOL_TAG) CMiniportTopology(UnknownOuter);
    if (pMiniport == NULL)
    {
        return STATUS_INSUFFICIENT_RESOURCES;
    }

    // The constructor hands out the first reference, which the caller (PortCls
    // via the adapter) owns.
    *Unknown = reinterpret_cast<IUnknown *>(static_cast<IMiniportTopology *>(pMiniport));

    return STATUS_SUCCESS;
}

#pragma code_seg("PAGE")
CMiniportTopology::CMiniportTopology(PUNKNOWN pUnknownOuter)
    : CEuterpeUnknown(pUnknownOuter)
{
    PAGED_CODE();
}

#pragma code_seg("PAGE")
CMiniportTopology::~CMiniportTopology()
{
    PAGED_CODE();
}

//---------------------------------------------------------------------------
// IMiniportTopology.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportTopology::DataRangeIntersection
(
    _In_  ULONG       PinId,
    _In_  PKSDATARANGE ClientDataRange,
    _In_  PKSDATARANGE MyDataRange,
    _In_  ULONG       OutputBufferLength,
    _Out_writes_bytes_to_opt_(OutputBufferLength, *ResultantFormatLength)
          PVOID       ResultantFormat,
    _Out_ PULONG      ResultantFormatLength
)
{
    UNREFERENCED_PARAMETER(PinId);
    UNREFERENCED_PARAMETER(ClientDataRange);
    UNREFERENCED_PARAMETER(MyDataRange);
    UNREFERENCED_PARAMETER(OutputBufferLength);
    UNREFERENCED_PARAMETER(ResultantFormat);
    UNREFERENCED_PARAMETER(ResultantFormatLength);

    PAGED_CODE();

    // Let the PortCls class handler build the intersection from the single
    // analog range advertised on every bridge pin.
    return STATUS_NOT_IMPLEMENTED;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportTopology::GetDescription(_Out_ PPCFILTER_DESCRIPTOR * OutFilterDescriptor)
{
    PAGED_CODE();

    ASSERT(OutFilterDescriptor);

    *OutFilterDescriptor = &g_TopoFilterDescriptor;

    return STATUS_SUCCESS;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportTopology::Init
(
    _In_ PUNKNOWN       UnknownAdapter,
    _In_ PRESOURCELIST  ResourceList,
    _In_ PPORTTOPOLOGY  Port
)
{
    UNREFERENCED_PARAMETER(UnknownAdapter);
    UNREFERENCED_PARAMETER(ResourceList);
    UNREFERENCED_PARAMETER(Port);

    PAGED_CODE();

    ASSERT(UnknownAdapter);
    ASSERT(Port);

    return STATUS_SUCCESS;
}

STDMETHODIMP_(NTSTATUS)
CMiniportTopology::NonDelegatingQueryInterface(REFIID Interface, PVOID * Object)
{
    ASSERT(Object);

    if (IsEqualGUIDAligned(Interface, IID_IUnknown))
    {
        *Object = PVOID(PUNKNOWN(PMINIPORTTOPOLOGY(this)));
    }
    else if (IsEqualGUIDAligned(Interface, IID_IMiniport))
    {
        *Object = PVOID(PMINIPORT(this));
    }
    else if (IsEqualGUIDAligned(Interface, IID_IMiniportTopology))
    {
        *Object = PVOID(PMINIPORTTOPOLOGY(this));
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
