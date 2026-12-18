// EUTERPE virtual audio device - kernel C++ allocation operators.
//
// The WDM C++ runtime offers no default operator new/delete, so every driver
// allocation is routed through these operators, which use the shared pool tag
// defined in common.h. Callers pick the pool flags explicitly:
//
//     PVOID p = new (NonPagedPoolNx, EUTERPE_POOL_TAG) CMyObject();
//
// Memory is zeroed so freshly constructed objects start from a defined state.

#include "common.h"

// Allocate a zero-initialised block from the requested pool.
PVOID __cdecl
operator new(size_t Size, POOL_FLAGS PoolType, ULONG Tag)
{
    // ExAllocatePool2 returns NULL on failure; the driver treats that as
    // STATUS_INSUFFICIENT_RESOURCES by propagating the NULL pointer.
    PVOID pData = ExAllocatePool2(PoolType, Size, Tag);
    if (pData != NULL)
    {
        RtlZeroMemory(pData, Size);
    }
    return pData;
}

// Free a block previously produced by the tagged placement new above.
void __cdecl
operator delete(PVOID pDoomed)
{
    if (pDoomed != NULL)
    {
        ExFreePool(pDoomed);
    }
}

// Matching delete for the tagged placement new. The extra arguments are only
// used by the language to pair with the allocation; the pointer is enough to
// free the block.
void __cdecl
operator delete(PVOID pDoomed, POOL_FLAGS /*PoolType*/, ULONG /*Tag*/)
{
    if (pDoomed != NULL)
    {
        ExFreePool(pDoomed);
    }
}
