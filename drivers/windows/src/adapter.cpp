// EUTERPE virtual audio device - adapter (function driver) implementation.
//
// This is the WDM/PortCls adapter. It ports the WDM core of the SYSVAD sample:
// DriverEntry initialises the PortCls class driver, AddDevice lets PortCls
// create the function device object and StartDevice installs the three audio
// subdevices (render wave, capture wave and the shared topology filter) and
// wires their bridge pins together. No hardware resources are used; the device
// is root-enumerated.
//
// INITGUID: every GUID referenced by the driver (PortCls class/interface ids and
// the KS category ids) is instantiated exactly once, in this translation unit.
// All other translation units only see the extern declarations.

#define INITGUID

#include "common.h"
#include "adapter.h"
#include "minwavert.h"
#include "miniporttopology.h"

// Number of subdevices PortCls must reserve room for: render wave, capture
// wave and topology.
#define EUTERPE_MAX_SUBDEVICES 3

#ifndef SAFE_RELEASE
#define SAFE_RELEASE(p)         \
    {                           \
        if ((p) != NULL)        \
        {                       \
            (p)->Release();     \
            (p) = NULL;         \
        }                       \
    }
#endif

//---------------------------------------------------------------------------
// Driver entry points.
//---------------------------------------------------------------------------

// Unload routine PortCls installed, chained from our own.
typedef void (*fnPcDriverUnload)(PDRIVER_OBJECT);
static fnPcDriverUnload gPCDriverUnloadRoutine = NULL;

#pragma code_seg("INIT")
extern "C" NTSTATUS
DriverEntry
(
    _In_ PDRIVER_OBJECT  DriverObject,
    _In_ PUNICODE_STRING RegistryPathName
)
{
    NTSTATUS ntStatus;

    // Let PortCls initialise the class driver and set up the standard dispatch
    // table for audio devices.
    ntStatus = PcInitializeAdapterDriver(DriverObject, RegistryPathName,
                                         (PDRIVER_ADD_DEVICE)AddDevice);
    if (!NT_SUCCESS(ntStatus))
    {
        return ntStatus;
    }

    // Intercept stop / remove / surprise-removal so the adapter common object
    // can be released.
    DriverObject->MajorFunction[IRP_MJ_PNP] = PnpHandler;

    // Chain to the unload routine PortCls installed.
    gPCDriverUnloadRoutine = DriverObject->DriverUnload;
    DriverObject->DriverUnload = DriverUnload;

    return STATUS_SUCCESS;
}

#pragma code_seg()
void
DriverUnload
(
    _In_ PDRIVER_OBJECT DriverObject
)
{
    if (gPCDriverUnloadRoutine != NULL)
    {
        gPCDriverUnloadRoutine(DriverObject);
    }
}

#pragma code_seg("PAGE")
NTSTATUS
AddDevice
(
    _In_ PDRIVER_OBJECT DriverObject,
    _In_ PDEVICE_OBJECT PhysicalDeviceObject
)
{
    PAGED_CODE();

    // PortCls creates the function device object and calls StartDevice once the
    // device is started.
    return PcAddAdapterDevice(DriverObject,
                              PhysicalDeviceObject,
                              PCPFNSTARTDEVICE(StartDevice),
                              EUTERPE_MAX_SUBDEVICES,
                              0);
}

#pragma code_seg("PAGE")
NTSTATUS
PnpHandler
(
    _In_    PDEVICE_OBJECT DeviceObject,
    _Inout_ PIRP           Irp
)
{
    PAGED_CODE();

    ASSERT(DeviceObject);
    ASSERT(Irp);

    PIO_STACK_LOCATION stack = IoGetCurrentIrpStackLocation(Irp);

    switch (stack->MinorFunction)
    {
        case IRP_MN_REMOVE_DEVICE:
        case IRP_MN_SURPRISE_REMOVAL:
        case IRP_MN_STOP_DEVICE:
        {
            PortClassDeviceContext *ext =
                static_cast<PortClassDeviceContext *>(DeviceObject->DeviceExtension);

            if (ext->m_pCommon != NULL)
            {
                ext->m_pCommon->Cleanup();
                ext->m_pCommon->Release();
                ext->m_pCommon = NULL;
            }
            break;
        }

        default:
            break;
    }

    // Let PortCls finish processing the IRP; it also unregisters the
    // subdevices on removal.
    return PcDispatchIrp(DeviceObject, Irp);
}

//---------------------------------------------------------------------------
// Power management.
//---------------------------------------------------------------------------

// The inline IUnknown methods the class body pulls in below must not land in a
// pageable segment: QueryInterface/AddRef/Release may run at raised IRQL.
#pragma code_seg()

// The virtual device has no power-consuming hardware, so every state change is
// accepted and nothing has to be saved or restored.
class CAdapterCommon :
    public IAdapterCommon,
    public IAdapterPowerManagement,
    public CEuterpeUnknown
{
public:
    CAdapterCommon(PUNKNOWN pUnknownOuter);
    ~CAdapterCommon();

    EUTERPE_DECLARE_STD_UNKNOWN();
    IMP_IAdapterPowerManagement;

    // IAdapterCommon.
    STDMETHODIMP_(NTSTATUS) Init(_In_ PDEVICE_OBJECT DeviceObject) override;
    STDMETHODIMP_(PDEVICE_OBJECT) GetDeviceObject() override;
    STDMETHODIMP_(PDEVICE_OBJECT) GetPhysicalDeviceObject() override;
    STDMETHODIMP_(NTSTATUS) InstallSubdevice
    (
        _In_            PIRP                        Irp,
        _In_            PCWSTR                      Name,
        _In_            const GUID *                PortClassId,
        _In_            const GUID *                MiniportClassId,
        _In_opt_        PEUTERPE_CREATE_MINIPORT    MiniportCreate,
        _In_            BOOLEAN                     Capture,
        _Out_opt_       PUNKNOWN *                  OutPort
    ) override;
    STDMETHODIMP_(NTSTATUS) UnregisterSubdevice
    (
        _In_opt_ PUNKNOWN UnknownPort
    ) override;
    STDMETHODIMP_(void) Cleanup() override;

private:
    PDEVICE_OBJECT m_pDeviceObject;
    PDEVICE_OBJECT m_pPhysicalDeviceObject;
    POWER_STATE    m_PowerState;
};

#pragma code_seg("PAGE")
CAdapterCommon::CAdapterCommon(PUNKNOWN pUnknownOuter)
    : CEuterpeUnknown(pUnknownOuter),
      m_pDeviceObject(NULL),
      m_pPhysicalDeviceObject(NULL)
{
    PAGED_CODE();

    m_PowerState.DeviceState = PowerDeviceD0;
}

#pragma code_seg("PAGE")
CAdapterCommon::~CAdapterCommon()
{
    PAGED_CODE();
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CAdapterCommon::Init(_In_ PDEVICE_OBJECT DeviceObject)
{
    PAGED_CODE();

    ASSERT(DeviceObject);

    m_pDeviceObject = DeviceObject;
    m_pPhysicalDeviceObject = NULL;

    return PcGetPhysicalDeviceObject(DeviceObject, &m_pPhysicalDeviceObject);
}

#pragma code_seg("PAGE")
STDMETHODIMP_(PDEVICE_OBJECT)
CAdapterCommon::GetDeviceObject()
{
    PAGED_CODE();

    return m_pDeviceObject;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(PDEVICE_OBJECT)
CAdapterCommon::GetPhysicalDeviceObject()
{
    PAGED_CODE();

    return m_pPhysicalDeviceObject;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CAdapterCommon::InstallSubdevice
(
    _In_            PIRP                        Irp,
    _In_            PCWSTR                      Name,
    _In_            const GUID *                PortClassId,
    _In_            const GUID *                MiniportClassId,
    _In_opt_        PEUTERPE_CREATE_MINIPORT    MiniportCreate,
    _In_            BOOLEAN                     Capture,
    _Out_opt_       PUNKNOWN *                  OutPort
)
{
    PAGED_CODE();

    ASSERT(Name != NULL);
    ASSERT(PortClassId != NULL);
    ASSERT(MiniportClassId != NULL);
    ASSERT(m_pDeviceObject != NULL);

    NTSTATUS       ntStatus;
    PPORT          port         = NULL;
    PUNKNOWN       miniport     = NULL;
    UNICODE_STRING referenceString;
    UNICODE_STRING symbolicLink;

    // Expose a disabled device interface so the endpoint can be enumerated.
    RtlZeroMemory(&symbolicLink, sizeof(symbolicLink));
    RtlInitUnicodeString(&referenceString, Name);

    ntStatus = IoRegisterDeviceInterface(m_pPhysicalDeviceObject,
                                         &KSCATEGORY_AUDIO,
                                         &referenceString,
                                         &symbolicLink);
    if (!NT_SUCCESS(ntStatus))
    {
        return ntStatus;
    }

    // The symbolic link itself is not needed.
    RtlFreeUnicodeString(&symbolicLink);

    // Create the port driver object.
    ntStatus = PcNewPort(&port, *PortClassId);
    if (!NT_SUCCESS(ntStatus))
    {
        return ntStatus;
    }

    // Create the miniport object.
    if (MiniportCreate != NULL)
    {
        ntStatus = MiniportCreate(&miniport,
                                  *MiniportClassId,
                                  NULL,
                                  POOL_FLAG_NON_PAGED,
                                  PUNKNOWN(static_cast<IAdapterCommon *>(this)),
                                  NULL,
                                  Capture);
    }
    else
    {
        ntStatus = PcNewMiniport((PMINIPORT *)&miniport, *MiniportClassId);
    }

    if (NT_SUCCESS(ntStatus))
    {
        // Bind port and miniport together. The virtual device owns no resources,
        // so the resource list is NULL.
#pragma warning(push)
        // IPort::Init is annotated with _In_ for ResourceList, but a
        // root-enumerated device has none.
#pragma warning(disable : 6387)
        ntStatus = port->Init(m_pDeviceObject,
                              Irp,
                              miniport,
                              PUNKNOWN(static_cast<IAdapterCommon *>(this)),
                              NULL);
#pragma warning(pop)
    }

    if (NT_SUCCESS(ntStatus))
    {
        ntStatus = PcRegisterSubdevice(m_pDeviceObject,
                                       const_cast<PWSTR>(Name),
                                       port);
    }

    if (NT_SUCCESS(ntStatus) && (OutPort != NULL))
    {
        // Hand back the port's IUnknown so the caller can register physical
        // connections between the subdevices.
        ntStatus = port->QueryInterface(IID_IUnknown, (PVOID *)OutPort);
    }

    if (port != NULL)
    {
        port->Release();
    }

    if (miniport != NULL)
    {
        miniport->Release();
    }

    return ntStatus;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(NTSTATUS)
CAdapterCommon::UnregisterSubdevice
(
    _In_opt_ PUNKNOWN UnknownPort
)
{
    PAGED_CODE();

    if (UnknownPort == NULL)
    {
        return STATUS_INVALID_PARAMETER;
    }

    NTSTATUS                ntStatus;
    PUNREGISTERSUBDEVICE    unregisterSubdevice = NULL;

    ntStatus = UnknownPort->QueryInterface(IID_IUnregisterSubdevice,
                                           (PVOID *)&unregisterSubdevice);
    if (NT_SUCCESS(ntStatus))
    {
        ntStatus = unregisterSubdevice->UnregisterSubdevice(m_pDeviceObject, UnknownPort);
        unregisterSubdevice->Release();
    }

    return ntStatus;
}

#pragma code_seg("PAGE")
STDMETHODIMP_(void)
CAdapterCommon::Cleanup()
{
    PAGED_CODE();

    // The adapter registers three static subdevices and holds no cached
    // references to them; PortCls unregisters them when the device is removed.
    // Nothing has to be released here.
}

#pragma code_seg()
STDMETHODIMP_(void)
CAdapterCommon::PowerChangeState(_In_ POWER_STATE NewState)
{
    // No hardware reacts to power changes, but the state is cached so it can be
    // reported back if needed.
    switch (NewState.DeviceState)
    {
        case PowerDeviceD0:
        case PowerDeviceD1:
        case PowerDeviceD2:
        case PowerDeviceD3:
            m_PowerState.DeviceState = NewState.DeviceState;
            break;

        default:
            break;
    }
}

#pragma code_seg()
STDMETHODIMP_(NTSTATUS)
CAdapterCommon::QueryPowerChangeState(_In_ POWER_STATE NewStateQuery)
{
    UNREFERENCED_PARAMETER(NewStateQuery);

    // Every device power state is supported.
    return STATUS_SUCCESS;
}

#pragma code_seg()
STDMETHODIMP_(NTSTATUS)
CAdapterCommon::QueryDeviceCapabilities
(
    _Inout_updates_bytes_(sizeof(DEVICE_CAPABILITIES)) PDEVICE_CAPABILITIES PowerDeviceCaps
)
{
    UNREFERENCED_PARAMETER(PowerDeviceCaps);

    // Keep the default system/device power mappings.
    return STATUS_SUCCESS;
}

STDMETHODIMP_(NTSTATUS)
CAdapterCommon::NonDelegatingQueryInterface(REFIID Interface, PVOID * Object)
{
    ASSERT(Object);

    if (IsEqualGUIDAligned(Interface, IID_IUnknown))
    {
        *Object = PVOID(PUNKNOWN(static_cast<IAdapterCommon *>(this)));
    }
    else if (IsEqualGUIDAligned(Interface, IID_IAdapterCommon))
    {
        *Object = PVOID(static_cast<IAdapterCommon *>(this));
    }
    else if (IsEqualGUIDAligned(Interface, IID_IAdapterPowerManagement))
    {
        *Object = PVOID(static_cast<IAdapterPowerManagement *>(this));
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

//---------------------------------------------------------------------------
// Factory.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
NTSTATUS
NewAdapterCommon
(
    _Out_           PUNKNOWN *  Unknown,
    _In_            REFCLSID    RefClsid,
    _In_opt_        PUNKNOWN    UnknownOuter,
    _In_            POOL_FLAGS  PoolFlags
)
{
    PAGED_CODE();

    UNREFERENCED_PARAMETER(RefClsid);

    ASSERT(Unknown);

    CAdapterCommon *pAdapter =
        new (PoolFlags, EUTERPE_POOL_TAG) CAdapterCommon(UnknownOuter);
    if (pAdapter == NULL)
    {
        return STATUS_INSUFFICIENT_RESOURCES;
    }

    // The constructor hands out the first reference. IID_IAdapterCommon is the
    // first base, so its IUnknown sits at the object's address.
    *Unknown = reinterpret_cast<IUnknown *>(static_cast<IAdapterCommon *>(pAdapter));

    return STATUS_SUCCESS;
}

//---------------------------------------------------------------------------
// Device start.
//---------------------------------------------------------------------------

#pragma code_seg("PAGE")
NTSTATUS
StartDevice
(
    _In_ PDEVICE_OBJECT DeviceObject,
    _In_ PIRP           Irp,
    _In_ PRESOURCELIST  ResourceList
)
{
    UNREFERENCED_PARAMETER(ResourceList);

    PAGED_CODE();

    ASSERT(DeviceObject);
    ASSERT(Irp);
    ASSERT(ResourceList);

    NTSTATUS                    ntStatus        = STATUS_SUCCESS;
    IAdapterCommon *            pAdapterCommon  = NULL;
    PUNKNOWN                    pUnknownCommon  = NULL;
    PUNKNOWN                    pUnknownRender  = NULL;
    PUNKNOWN                    pUnknownCapture = NULL;
    PUNKNOWN                    pUnknownTopology = NULL;
    PortClassDeviceContext *    pExtension =
        static_cast<PortClassDeviceContext *>(DeviceObject->DeviceExtension);

    // Create and initialise the adapter common object.
    ntStatus = NewAdapterCommon(&pUnknownCommon, IID_IAdapterCommon, NULL,
                                POOL_FLAG_NON_PAGED);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    ntStatus = pUnknownCommon->QueryInterface(IID_IAdapterCommon,
                                              (PVOID *)&pAdapterCommon);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    ntStatus = pAdapterCommon->Init(DeviceObject);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    // Register with PortCls for power management.
    ntStatus = PcRegisterAdapterPowerManagement(PUNKNOWN(pAdapterCommon),
                                                DeviceObject);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    // Render wave filter (host playback pin + bridge pin).
    ntStatus = pAdapterCommon->InstallSubdevice(Irp,
                                                EUTERPE_SUBDEVICE_WAVE_RENDER,
                                                &CLSID_PortWaveRT,
                                                &CLSID_PortWaveRT,
                                                CreateMiniportWaveRT,
                                                FALSE,
                                                &pUnknownRender);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    // Capture wave filter (bridge pin + host recording pin).
    ntStatus = pAdapterCommon->InstallSubdevice(Irp,
                                                EUTERPE_SUBDEVICE_WAVE_CAPTURE,
                                                &CLSID_PortWaveRT,
                                                &CLSID_PortWaveRT,
                                                CreateMiniportWaveRT,
                                                TRUE,
                                                &pUnknownCapture);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    // Shared topology filter (both render and capture bridge pins).
    ntStatus = pAdapterCommon->InstallSubdevice(Irp,
                                                EUTERPE_SUBDEVICE_TOPOLOGY,
                                                &CLSID_PortTopology,
                                                &CLSID_PortTopology,
                                                CreateMiniportTopology,
                                                FALSE,
                                                &pUnknownTopology);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    // Render path: render wave bridge pin -> topology wave-out source pin.
    ntStatus = PcRegisterPhysicalConnection(DeviceObject,
                                            pUnknownRender,
                                            EUTERPE_WAVE_RENDER_BRIDGE_PIN,
                                            pUnknownTopology,
                                            EUTERPE_TOPO_PIN_WAVEOUT_SOURCE);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

    // Capture path: topology wave-in source pin -> capture wave bridge pin.
    ntStatus = PcRegisterPhysicalConnection(DeviceObject,
                                            pUnknownTopology,
                                            EUTERPE_TOPO_PIN_WAVEIN_SOURCE,
                                            pUnknownCapture,
                                            EUTERPE_WAVE_CAPTURE_BRIDGE_PIN);
    if (!NT_SUCCESS(ntStatus))
    {
        goto Exit;
    }

Exit:
    // Stash the adapter common object so PnpHandler can clean it up.
    if (pAdapterCommon != NULL)
    {
        ASSERT(pExtension != NULL);
        pExtension->m_pCommon = pAdapterCommon;
    }

    SAFE_RELEASE(pUnknownRender);
    SAFE_RELEASE(pUnknownCapture);
    SAFE_RELEASE(pUnknownTopology);
    SAFE_RELEASE(pUnknownCommon);

    return ntStatus;
}
