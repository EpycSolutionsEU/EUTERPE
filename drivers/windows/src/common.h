// EUTERPE virtual audio device - shared definitions.
#pragma once

#include <ntddk.h>
#include <portcls.h>
#include <ksmedia.h>

// Four-character pool tag shared by every allocation this driver makes.
#define EUTERPE_POOL_TAG 'PDAV'

// Upper bound for a single WaveRT streaming buffer.
#define EUTERPE_MAX_BUFFER_SIZE 0x00040000

// PCM capabilities the virtual device advertises.
#define EUTERPE_MIN_CHANNELS 1
#define EUTERPE_MAX_CHANNELS 2
#define EUTERPE_MIN_BITS_PER_SAMPLE 16
#define EUTERPE_MAX_BITS_PER_SAMPLE 32
#define EUTERPE_MIN_SAMPLE_RATE 8000
#define EUTERPE_MAX_SAMPLE_RATE 192000

// Friendly name the EUTERPE app greps for (must match byte-for-byte).
#define EUTERPE_FRIENDLY_NAME L"EUTERPE Virtual Audio Device"

// Subdevice (filter) names registered with PortCls.
#define EUTERPE_SUBDEVICE_WAVE_RENDER L"WaveRender"
#define EUTERPE_SUBDEVICE_WAVE_CAPTURE L"WaveCapture"
#define EUTERPE_SUBDEVICE_TOPOLOGY L"Topology"

// Identity used by the INF and the installer.
#define EUTERPE_HARDWARE_ID L"root\\EUTERPEVirtualAudioDevice"
#define EUTERPE_SERVICE_NAME L"EUTERPEVirtualAudioDevice"

// Wave filter pin id (one streaming pin per wave filter).
#define EUTERPE_WAVE_PIN_ID 0

// Wave filter bridge pin ids (the pins the adapter wires to the topology).
#define EUTERPE_WAVE_RENDER_BRIDGE_PIN 1
#define EUTERPE_WAVE_CAPTURE_BRIDGE_PIN 0

// Topology filter bridge pin ids.
#define EUTERPE_TOPO_PIN_WAVEOUT_SOURCE 0
#define EUTERPE_TOPO_PIN_LINEOUT_DEST 1
#define EUTERPE_TOPO_PIN_WAVEIN_SOURCE 2
#define EUTERPE_TOPO_PIN_LINEIN_DEST 3

// Non-delegating unknown interface (mirrors the WDK stdunk.h helper so the
// driver builds from this repository alone).
DECLARE_INTERFACE_(IEuterpeNonDelegatingUnknown, IUnknown)
{
    STDMETHOD(NonDelegatingQueryInterface)(THIS_ REFIID Interface, PVOID * Object) PURE;
    STDMETHOD_(ULONG, NonDelegatingAddRef)(THIS) PURE;
    STDMETHOD_(ULONG, NonDelegatingRelease)(THIS) PURE;
};

// Reference-counted base class. Concrete objects derive from one PortCls
// interface (which supplies IUnknown) and from CEuterpeUnknown, and open their
// body with EUTERPE_DECLARE_STD_UNKNOWN().
class CEuterpeUnknown : public IEuterpeNonDelegatingUnknown
{
public:
    CEuterpeUnknown(PUNKNOWN pUnknownOuter)
        : m_RefCount(1),
          m_pUnknownOuter(pUnknownOuter ? pUnknownOuter
                                        : (PIEuterpeNonDelegatingUnknown)this)
    {
    }

    virtual ~CEuterpeUnknown() {}

    // Outer unknown used for delegation; when none was supplied it is this.
    PIEuterpeNonDelegatingUnknown GetOuterUnknown() const
    {
        return m_pUnknownOuter;
    }

    STDMETHODIMP_(ULONG) NonDelegatingAddRef()
    {
        return (ULONG)InterlockedIncrement(&m_RefCount);
    }

    STDMETHODIMP_(ULONG) NonDelegatingRelease()
    {
        LONG refCount = InterlockedDecrement(&m_RefCount);
        if (refCount == 0)
        {
            delete this;
        }
        return (ULONG)refCount;
    }

protected:
    LONG m_RefCount;
    PIEuterpeNonDelegatingUnknown m_pUnknownOuter;
};

// Place at the top of every concrete object's class body. It declares the
// non-delegating query hook and supplies the IUnknown surface by delegating to
// the outer unknown.
#define EUTERPE_DECLARE_STD_UNKNOWN()                                                          \
    NTSTATUS NonDelegatingQueryInterface(REFIID Interface, PVOID * Object) override;           \
    STDMETHODIMP_(ULONG) AddRef() override { return GetOuterUnknown()->NonDelegatingAddRef(); }\
    STDMETHODIMP_(ULONG) Release() override { return GetOuterUnknown()->NonDelegatingRelease(); }\
    STDMETHODIMP QueryInterface(REFIID Interface, PVOID * Object) override                     \
    {                                                                                          \
        return GetOuterUnknown()->NonDelegatingQueryInterface(Interface, Object);              \
    }

// Convenience: bytes per second of a PCM format.
static __inline ULONG EuterpeBytesPerSecond(ULONG SampleRate, ULONG BlockAlign)
{
    return SampleRate * BlockAlign;
}

// Kernel C++ allocation operators (implemented in newdelete.cpp).
PVOID __cdecl operator new(size_t Size, POOL_FLAGS PoolType, ULONG Tag);
void __cdecl operator delete(PVOID pDoomed);
void __cdecl operator delete(PVOID pDoomed, POOL_FLAGS PoolType, ULONG Tag);
