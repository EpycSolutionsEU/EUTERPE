// EUTERPE virtual audio device - adapter (function driver) declarations.
//
// This header defines the small set of PortCls support types the driver needs
// (the WDK ships these only inside its own samples), the IAdapterCommon
// interface and the entry point prototypes shared by the adapter and the
// miniports.
#pragma once

#include "common.h"

// Physical connection between a topology bridge pin and a wave bridge pin.
typedef enum _CONNECTIONTYPE
{
    CONNECTIONTYPE_TOPOLOGY_OUTPUT = 0,
    CONNECTIONTYPE_WAVE_OUTPUT     = 1
} CONNECTIONTYPE;

typedef struct _PHYSICALCONNECTIONTABLE
{
    ULONG          ulTopology;
    ULONG          ulWave;
    CONNECTIONTYPE eType;
} PHYSICALCONNECTIONTABLE, *PPHYSICALCONNECTIONTABLE;

// Factory callback that constructs a wave or topology miniport. It mirrors the
// PortCls miniport create signature but replaces the sample's miniport pair
// with a plain capture flag.
typedef NTSTATUS (NTAPI *PEUTERPE_CREATE_MINIPORT)
(
    _Out_       PUNKNOWN *  Unknown,
    _In_        REFCLSID    RefClsId,
    _In_opt_    PUNKNOWN    UnknownOuter,
    _In_        POOL_FLAGS  PoolFlags,
    _In_        PUNKNOWN    UnknownAdapter,
    _In_opt_    PVOID       DeviceContext,
    _In_        BOOLEAN     Capture
);

struct IAdapterCommon;

// Layout of the PortCls function device object extension. The first
// PORT_CLASS_DEVICE_EXTENSION_SIZE bytes are reserved by PortCls; the adapter
// stores its common object in the first free slot so PnpHandler can reach it.
typedef struct _PortClassDeviceContext
{
    ULONG_PTR       m_pulReserved1[2];
    PDEVICE_OBJECT  m_DoNotUsePhysicalDeviceObject;
    PVOID           m_pvReserved2;
    PVOID           m_pvReserved3;
    IAdapterCommon *m_pCommon;
    PVOID           m_pvUnused1;
    PVOID           m_pvUnused2;
} PortClassDeviceContext;

// {8C4E1F30-2B7A-4D19-9E5C-1A2B3C4D5E6F}
DEFINE_GUID(IID_IAdapterCommon,
0x8c4e1f30, 0x2b7a, 0x4d19, 0x9e, 0x5c, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e, 0x6f);

DECLARE_INTERFACE_(IAdapterCommon, IUnknown)
{
    // Called once during StartDevice; stores the device objects.
    STDMETHOD_(NTSTATUS, Init)
    (
        THIS_
        _In_ PDEVICE_OBJECT DeviceObject
    ) PURE;

    STDMETHOD_(PDEVICE_OBJECT, GetDeviceObject)(THIS) PURE;
    STDMETHOD_(PDEVICE_OBJECT, GetPhysicalDeviceObject)(THIS) PURE;

    // Creates a port, a miniport and registers the pair as a subdevice.
    STDMETHOD_(NTSTATUS, InstallSubdevice)
    (
        THIS_
        _In_            PIRP                        Irp,
        _In_            PCWSTR                      Name,
        _In_            const GUID *                PortClassId,
        _In_            const GUID *                MiniportClassId,
        _In_opt_        PEUTERPE_CREATE_MINIPORT    MiniportCreate,
        _In_            BOOLEAN                     Capture,
        _Out_opt_       PUNKNOWN *                  OutPort
    ) PURE;

    // Unregisters a subdevice previously returned by InstallSubdevice.
    STDMETHOD_(NTSTATUS, UnregisterSubdevice)
    (
        THIS_
        _In_opt_ PUNKNOWN UnknownPort
    ) PURE;

    // Releases every resource acquired during Init. Safe to call twice.
    STDMETHOD_(void, Cleanup)(THIS) PURE;
};

// Creates the adapter common object. Called from StartDevice.
NTSTATUS
NewAdapterCommon
(
    _Out_           PUNKNOWN *  Unknown,
    _In_            REFCLSID    RefClsid,
    _In_opt_        PUNKNOWN    UnknownOuter,
    _In_            POOL_FLAGS  PoolFlags
);

// Driver entry points (implemented in adapter.cpp).
DRIVER_INITIALIZE DriverEntry;
DRIVER_ADD_DEVICE AddDevice;
DRIVER_UNLOAD     DriverUnload;

NTSTATUS
StartDevice
(
    _In_ PDEVICE_OBJECT DeviceObject,
    _In_ PIRP           Irp,
    _In_ PRESOURCELIST  ResourceList
);

NTSTATUS
PnpHandler
(
    _In_    PDEVICE_OBJECT DeviceObject,
    _Inout_ PIRP           Irp
);
