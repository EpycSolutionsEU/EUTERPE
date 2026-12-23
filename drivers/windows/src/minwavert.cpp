// EUTERPE virtual audio device - WaveRT wave miniport implementation.
//
// The wave filter exposes two pins: a host-facing streaming pin (pin 0, the pin
// the audio engine opens) and a bridge pin (pin 1) that is wired to the
// topology filter. Render and capture share this implementation; the direction
// is fixed at construction time.

#include "common.h"
#include "adapter.h"
#include "minwavert.h"
#include "minwavertstream.h"

// Maximum number of concurrent streams on the streaming pin.
#define EUTERPE_WAVE_MAX_INSTANCES 1

// Host-facing streaming pin index. The render filter lists the streaming pin
// first (index 0, EUTERPE_WAVE_PIN_ID); the capture filter lists the bridge pin
// first, so its streaming pin sits at index 1.
#define EUTERPE_WAVE_CAPTURE_HOST_PIN 1

//---------------------------------------------------------------------------
// Data ranges.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")

// PCM streaming range accepted on the host pin.
static KSDATARANGE_AUDIO g_WaveStreamDataRanges[] =
{
    {
        {
            sizeof(KSDATARANGE_AUDIO),
            0,
            0,
            0,
            STATICGUIDOF(KSDATAFORMAT_TYPE_AUDIO),
            STATICGUIDOF(KSDATAFORMAT_SUBTYPE_PCM),
            STATICGUIDOF(KSDATAFORMAT_SPECIFIER_WAVEFORMATEX)
        },
        EUTERPE_MAX_CHANNELS,
        EUTERPE_MIN_BITS_PER_SAMPLE,
        EUTERPE_MAX_BITS_PER_SAMPLE,
        EUTERPE_MIN_SAMPLE_RATE,
        EUTERPE_MAX_SAMPLE_RATE
    }
};

static PKSDATARANGE g_WaveStreamDataRangePointers[] =
{
    PKSDATARANGE(&g_WaveStreamDataRanges[0])
};

// Analog bridge range used on the pin towards the topology filter.
static KSDATARANGE g_WaveBridgeDataRanges[] =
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

static PKSDATARANGE g_WaveBridgeDataRangePointers[] =
{
    &g_WaveBridgeDataRanges[0]
};

//---------------------------------------------------------------------------
// Pin, connection and filter descriptors.
//---------------------------------------------------------------------------

// Render filter: host writes into pin 0, pin 1 feeds the topology.
static PCPIN_DESCRIPTOR g_WaveRenderPins[] =
{
    {
        EUTERPE_WAVE_MAX_INSTANCES,
        EUTERPE_WAVE_MAX_INSTANCES,
        0,
        NULL,
        {
            0,
            NULL,
            0,
            NULL,
            SIZEOF_ARRAY(g_WaveStreamDataRangePointers),
            g_WaveStreamDataRangePointers,
            KSPIN_DATAFLOW_IN,
            KSPIN_COMMUNICATION_SINK,
            &KSCATEGORY_AUDIO,
            NULL,
            0
        }
    },
    {
        0,
        0,
        0,
        NULL,
        {
            0,
            NULL,
            0,
            NULL,
            SIZEOF_ARRAY(g_WaveBridgeDataRangePointers),
            g_WaveBridgeDataRangePointers,
            KSPIN_DATAFLOW_OUT,
            KSPIN_COMMUNICATION_NONE,
            &KSCATEGORY_AUDIO,
            NULL,
            0
        }
    }
};

// Capture filter: pin 0 is the bridge from the topology, pin 1 is read by the
// host.
static PCPIN_DESCRIPTOR g_WaveCapturePins[] =
{
    {
        0,
        0,
        0,
        NULL,
        {
            0,
            NULL,
            0,
            NULL,
            SIZEOF_ARRAY(g_WaveBridgeDataRangePointers),
            g_WaveBridgeDataRangePointers,
            KSPIN_DATAFLOW_IN,
            KSPIN_COMMUNICATION_NONE,
            &KSCATEGORY_AUDIO,
            NULL,
            0
        }
    },
    {
        EUTERPE_WAVE_MAX_INSTANCES,
        EUTERPE_WAVE_MAX_INSTANCES,
        0,
        NULL,
        {
            0,
            NULL,
            0,
            NULL,
            SIZEOF_ARRAY(g_WaveStreamDataRangePointers),
            g_WaveStreamDataRangePointers,
            KSPIN_DATAFLOW_OUT,
            KSPIN_COMMUNICATION_SINK,
            &KSCATEGORY_AUDIO,
            &KSAUDFNAME_RECORDING_CONTROL,
            0
        }
    }
};

static PCCONNECTION_DESCRIPTOR g_WaveRenderConnections[] =
{
    { PCFILTER_NODE, EUTERPE_WAVE_PIN_ID, PCFILTER_NODE,
      EUTERPE_WAVE_RENDER_BRIDGE_PIN }
};

static PCCONNECTION_DESCRIPTOR g_WaveCaptureConnections[] =
{
    { PCFILTER_NODE, EUTERPE_WAVE_CAPTURE_BRIDGE_PIN, PCFILTER_NODE,
      EUTERPE_WAVE_CAPTURE_HOST_PIN }
};

static PCFILTER_DESCRIPTOR g_WaveRenderFilterDescriptor =
{
    0,
    NULL,
    sizeof(PCPIN_DESCRIPTOR),
    SIZEOF_ARRAY(g_WaveRenderPins),
    g_WaveRenderPins,
    sizeof(PCNODE_DESCRIPTOR),
    0,
    NULL,
    SIZEOF_ARRAY(g_WaveRenderConnections),
    g_WaveRenderConnections,
    0,
    NULL
};

static PCFILTER_DESCRIPTOR g_WaveCaptureFilterDescriptor =
{
    0,
    NULL,
    sizeof(PCPIN_DESCRIPTOR),
    SIZEOF_ARRAY(g_WaveCapturePins),
    g_WaveCapturePins,
    sizeof(PCNODE_DESCRIPTOR),
    0,
    NULL,
    SIZEOF_ARRAY(g_WaveCaptureConnections),
    g_WaveCaptureConnections,
    0,
    NULL
};

//---------------------------------------------------------------------------
// Factory and lifetime.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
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
)
{
    UNREFERENCED_PARAMETER(RefClsId);
    UNREFERENCED_PARAMETER(UnknownAdapter);
    UNREFERENCED_PARAMETER(DeviceContext);

    PAGED_CODE();

    ASSERT(Unknown);

    CMiniportWaveRT *pMiniport =
        new (PoolFlags, EUTERPE_POOL_TAG) CMiniportWaveRT(UnknownOuter, Capture);
    if (pMiniport == NULL)
    {
        return STATUS_INSUFFICIENT_RESOURCES;
    }

    // The constructor hands out the first reference, which the caller (PortCls
    // via the adapter) owns.
    *Unknown = reinterpret_cast<IUnknown *>(static_cast<IMiniportWaveRT *>(pMiniport));

    return STATUS_SUCCESS;
}

#pragma code_seg("PAGE")
CMiniportWaveRT::CMiniportWaveRT(PUNKNOWN pUnknownOuter, BOOLEAN Capture)
    : CEuterpeUnknown(pUnknownOuter),
      m_pFilterDescriptor(Capture ? &g_WaveCaptureFilterDescriptor
                                  : &g_WaveRenderFilterDescriptor),
      m_bCapture(Capture),
      m_ulStreams(0)
{
    PAGED_CODE();
}

#pragma code_seg("PAGE")
CMiniportWaveRT::~CMiniportWaveRT()
{
    PAGED_CODE();
}

//---------------------------------------------------------------------------
// IMiniportWaveRT.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRT::DataRangeIntersection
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

    // This driver advertises a single PCM range per streaming pin; let the
    // PortCls class handler build the resulting format from that range.
    return STATUS_NOT_IMPLEMENTED;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRT::GetDescription(_Out_ PPCFILTER_DESCRIPTOR * OutFilterDescriptor)
{
    PAGED_CODE();

    ASSERT(OutFilterDescriptor);

    *OutFilterDescriptor = m_pFilterDescriptor;

    return STATUS_SUCCESS;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRT::Init
(
    _In_ PUNKNOWN       UnknownAdapter,
    _In_ PRESOURCELIST  ResourceList,
    _In_ PPORTWAVERT    Port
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

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRT::NewStream
(
    _Out_ PMINIPORTWAVERTSTREAM * Stream,
    _In_  PPORTWAVERTSTREAM       PortStream,
    _In_  ULONG                   Pin,
    _In_  BOOLEAN                 Capture,
    _In_  PKSDATAFORMAT           DataFormat
)
{
    PAGED_CODE();

    if ((Stream == NULL) || (PortStream == NULL) || (DataFormat == NULL))
    {
        return STATUS_INVALID_PARAMETER;
    }

    // Only the host-facing streaming pin accepts a stream, and its index depends
    // on the direction: index 0 for render, index 1 for capture.
    ULONG hostPin = m_bCapture ? EUTERPE_WAVE_CAPTURE_HOST_PIN : EUTERPE_WAVE_PIN_ID;
    if ((Pin != hostPin) || (Capture != m_bCapture))
    {
        return STATUS_INVALID_PARAMETER;
    }

    NTSTATUS status = StreamCreated();
    if (!NT_SUCCESS(status))
    {
        return status;
    }

    CMiniportWaveRTStream *pStream =
        new (POOL_FLAG_NON_PAGED, EUTERPE_POOL_TAG) CMiniportWaveRTStream(NULL);
    if (pStream == NULL)
    {
        StreamClosed();
        return STATUS_INSUFFICIENT_RESOURCES;
    }

    status = pStream->Init(this, PortStream, Pin, Capture, DataFormat);
    if (!NT_SUCCESS(status))
    {
        pStream->Release();
        StreamClosed();
        return status;
    }

    // The caller owns the initial reference returned here.
    *Stream = static_cast<IMiniportWaveRTStream *>(pStream);

    return STATUS_SUCCESS;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CMiniportWaveRT::GetDeviceDescription(_Out_ PDEVICE_DESCRIPTION DeviceDescription)
{
    PAGED_CODE();

    ASSERT(DeviceDescription);

    RtlZeroMemory(DeviceDescription, sizeof(DEVICE_DESCRIPTION));
    DeviceDescription->Master = TRUE;
    DeviceDescription->ScatterGather = TRUE;
    DeviceDescription->Dma32BitAddresses = TRUE;
    DeviceDescription->InterfaceType = PCIBus;
    DeviceDescription->MaximumLength = 0xFFFFFFFF;

    return STATUS_SUCCESS;
}

//---------------------------------------------------------------------------
// Stream bookkeeping and unknown.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
NTSTATUS CMiniportWaveRT::StreamCreated()
{
    PAGED_CODE();

    if (m_ulStreams >= EUTERPE_WAVE_MAX_INSTANCES)
    {
        return STATUS_INSUFFICIENT_RESOURCES;
    }

    m_ulStreams++;
    return STATUS_SUCCESS;
}

void CMiniportWaveRT::StreamClosed()
{
    ASSERT(m_ulStreams > 0);
    if (m_ulStreams > 0)
    {
        m_ulStreams--;
    }
}

STDMETHODIMP_(NTSTATUS)
CMiniportWaveRT::NonDelegatingQueryInterface(REFIID Interface, PVOID * Object)
{
    ASSERT(Object);

    if (IsEqualGUIDAligned(Interface, IID_IUnknown))
    {
        *Object = PVOID(PUNKNOWN(PMINIPORTWAVERT(this)));
    }
    else if (IsEqualGUIDAligned(Interface, IID_IMiniport))
    {
        *Object = PVOID(PMINIPORT(this));
    }
    else if (IsEqualGUIDAligned(Interface, IID_IMiniportWaveRT))
    {
        *Object = PVOID(PMINIPORTWAVERT(this));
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
