/*
 * EUTERPE virtual audio device — a CoreAudio AudioServerPlugIn.
 *
 * This is a real HAL plug-in: once installed into
 * `/Library/Audio/Plug-Ins/HAL` (system-wide) or
 * `~/Library/Audio/Plug-Ins/HAL` (user-local), CoreAudio loads it and the
 * device appears as a normal audio endpoint to every application. It is a
 * stereo loopback: audio an application renders into the output side is made
 * available on the input side so another application (for example EUTERPE
 * itself) can capture it.
 *
 * The plug-in implements the AudioServerPlugInDriverInterface C ABI declared in
 * `<CoreAudio/AudioServerPlugIn.h>`. The object layout follows the CFPlugIn COM
 * convention: the first field of the driver object is a pointer to its static
 * vtable, and the exported factory returns the address of that object.
 *
 * Design notes:
 *   * The device is sample-rate agnostic between 44.1 kHz and 96 kHz; the
 *     nominal rate defaults to 48 kHz.
 *   * The loopback ring buffer is a bounded single-producer/single-consumer
 *     buffer. It is intentionally simple: on overflow the oldest frames are
 *     dropped and on underrun the input side emits silence. It never reports a
 *     reading it does not have.
 *   * Everything the plug-in owns is static; there is exactly one device.
 */

#include <CoreAudio/AudioServerPlugIn.h>
#include <CoreAudio/AudioHardware.h>
#include <CoreFoundation/CoreFoundation.h>
#include <mach/mach_time.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

/* ------------------------------------------------------------------------- */
/* Fixed identities                                                           */
/* ------------------------------------------------------------------------- */

/* Object ids: the plug-in, one device and its two streams. */
enum {
    kObjectID_PlugIn = kAudioObjectPlugInObject, /* 1 */
    kObjectID_Device = 2,
    kObjectID_Stream_Output = 3,
    kObjectID_Stream_Input = 4
};

/* The factory UUID the Info.plist maps into the plug-in type. */
#define kFactoryUUID_String "6F3E4B2A-1C2D-4E5F-8A9B-0C1D2E3F4A5B"

#define kDevice_UID "com.euterpe.virtual.device"
#define kDevice_ModelUID "com.euterpe.virtual.device.model"
#define kDevice_Name "EUTERPE Virtual Audio Device"
#define kDevice_Manufacturer "EpycSolutions"

/* Stereo. */
#define kNumberOfChannels 2
#define kDefaultSampleRate 48000.0
#define kMinSampleRate 44100.0
#define kMaxSampleRate 96000.0

/* Zero time stamp period in frames. A power of two keeps the arithmetic cheap. */
#define kZeroTimeStampPeriod 16384

/* Loopback ring capacity in frames (about one second at 96 kHz). Must be a
 * power of two so the wrap is a mask. */
#define kRingFrames (1u << 17)
#define kRingMask (kRingFrames - 1u)

/* ------------------------------------------------------------------------- */
/* The driver object and its vtable                                           */
/* ------------------------------------------------------------------------- */

typedef struct EUTERPEVirtualAudioDevice {
    /*
     * Must be the first field: the host reinterprets the object address as a
     * pointer to the vtable pointer (AudioServerPlugInDriverRef).
     */
    AudioServerPlugInDriverInterface* mInterface;

    _Atomic UInt32 mRefCount;
    AudioServerPlugInHostRef mHost;

    /* Sample rate and clock state. */
    Float64 mSampleRate;
    UInt64 mHostTime;
    UInt64 mSeed;

    /* Running state (IO started by at least one client). */
    _Atomic UInt32 mRunning;
    _Atomic UInt32 mStartCount;
    UInt32 mIsAlive;

    /* Loopback ring: planar stereo Float32. Producers write mWriteFrame,
     * consumers read mReadFrame; both are free-running frame counters. */
    float* mRingLeft;
    float* mRingRight;
    _Atomic UInt64 mWriteFrame;
    _Atomic UInt64 mReadFrame;
} EUTERPEVirtualAudioDevice;

static EUTERPEVirtualAudioDevice gDriver;

/* Property helpers -------------------------------------------------------- */

static OSStatus EUTERPE_QueryInterface(void* inDriver, REFIID inUUID, LPVOID* outInterface);
static ULONG EUTERPE_AddRef(void* inDriver);
static ULONG EUTERPE_Release(void* inDriver);

static OSStatus EUTERPE_Initialize(AudioServerPlugInDriverRef inDriver, AudioServerPlugInHostRef inHost);
static OSStatus EUTERPE_CreateDevice(AudioServerPlugInDriverRef inDriver, CFDictionaryRef inDescription, const AudioServerPlugInClientInfo* inClientInfo, AudioObjectID* outDeviceObjectID);
static OSStatus EUTERPE_DestroyDevice(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID);
static OSStatus EUTERPE_AddDeviceClient(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, const AudioServerPlugInClientInfo* inClientInfo);
static OSStatus EUTERPE_RemoveDeviceClient(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, const AudioServerPlugInClientInfo* inClientInfo);
static OSStatus EUTERPE_PerformDeviceConfigurationChange(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt64 inChangeAction, void* inChangeInfo);
static OSStatus EUTERPE_AbortDeviceConfigurationChange(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt64 inChangeAction, void* inChangeInfo);

static Boolean EUTERPE_HasProperty(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress);
static OSStatus EUTERPE_IsPropertySettable(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, Boolean* outIsSettable);
static OSStatus EUTERPE_GetPropertyDataSize(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, UInt32 inQualifierDataSize, const void* inQualifierData, UInt32* outDataSize);
static OSStatus EUTERPE_GetPropertyData(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, UInt32 inQualifierDataSize, const void* inQualifierData, UInt32 inDataSize, UInt32* outDataSize, void* outData);
static OSStatus EUTERPE_SetPropertyData(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, UInt32 inQualifierDataSize, const void* inQualifierData, UInt32 inDataSize, const void* inData);

static OSStatus EUTERPE_StartIO(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID);
static OSStatus EUTERPE_StopIO(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID);
static OSStatus EUTERPE_GetZeroTimeStamp(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, Float64* outSampleTime, UInt64* outHostTime, UInt64* outSeed);
static OSStatus EUTERPE_WillDoIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, UInt32 inOperationID, Boolean* outWillDo, Boolean* outWillDoInPlace);
static OSStatus EUTERPE_BeginIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, UInt32 inOperationID, UInt32 inIOBufferFrameSize, const AudioServerPlugInIOCycleInfo* inIOCycleInfo);
static OSStatus EUTERPE_DoIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, AudioObjectID inStreamObjectID, UInt32 inClientID, UInt32 inOperationID, UInt32 inIOBufferFrameSize, const AudioServerPlugInIOCycleInfo* inIOCycleInfo, void* ioMainBuffer, void* ioSecondaryBuffer);
static OSStatus EUTERPE_EndIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, UInt32 inOperationID, UInt32 inIOBufferFrameSize, const AudioServerPlugInIOCycleInfo* inIOCycleInfo);

/*
 * The static vtable. The leading NULL is the COM `_reserved` slot every
 * CoreAudio C interface begins with; the remaining entries must follow the
 * declaration order in `<CoreAudio/AudioServerPlugIn.h>` exactly.
 */
static AudioServerPlugInDriverInterface gDriverInterface = {
    NULL,
    EUTERPE_QueryInterface,
    EUTERPE_AddRef,
    EUTERPE_Release,
    EUTERPE_Initialize,
    EUTERPE_CreateDevice,
    EUTERPE_DestroyDevice,
    EUTERPE_AddDeviceClient,
    EUTERPE_RemoveDeviceClient,
    EUTERPE_PerformDeviceConfigurationChange,
    EUTERPE_AbortDeviceConfigurationChange,
    EUTERPE_HasProperty,
    EUTERPE_IsPropertySettable,
    EUTERPE_GetPropertyDataSize,
    EUTERPE_GetPropertyData,
    EUTERPE_SetPropertyData,
    EUTERPE_StartIO,
    EUTERPE_StopIO,
    EUTERPE_GetZeroTimeStamp,
    EUTERPE_WillDoIOOperation,
    EUTERPE_BeginIOOperation,
    EUTERPE_DoIOOperation,
    EUTERPE_EndIOOperation
};

/* ------------------------------------------------------------------------- */
/* CFPlugIn factory                                                           */
/* ------------------------------------------------------------------------- */

/*
 * The symbol the bundle's Info.plist points at. The host calls it to obtain the
 * driver object for the AudioServerPlugIn type; any other type is refused.
 */
__attribute__((visibility("default")))
void* EUTERPEVirtualAudioDeviceFactory(CFAllocatorRef inAllocator, CFUUIDRef inRequestedTypeUUID)
{
    (void)inAllocator;
    if (CFEqual(inRequestedTypeUUID, kAudioServerPlugInTypeUUID)) {
        return (void*)&gDriver;
    }
    return NULL;
}

/* ------------------------------------------------------------------------- */
/* Small helpers                                                              */
/* ------------------------------------------------------------------------- */

/*
 * The host passes interface ids as raw CFUUIDBytes, so comparing with CFEqual
 * is not possible; compare the 16 bytes against the expected CFUUID instead.
 */
static bool UUIDMatches(REFIID inUUID, CFUUIDRef inExpected)
{
    CFUUIDBytes expected = CFUUIDGetUUIDBytes(inExpected);
    return memcmp(&inUUID, &expected, sizeof(CFUUIDBytes)) == 0;
}

/* Default ASBD for a stereo Float32 stream at the given rate. */
static AudioStreamBasicDescription makeFormat(Float64 rate)
{
    AudioStreamBasicDescription format;
    memset(&format, 0, sizeof(format));
    format.mSampleRate = rate;
    format.mFormatID = kAudioFormatLinearPCM;
    format.mFormatFlags = kAudioFormatFlagsNativeFloatPacked | kAudioFormatFlagIsNonInterleaved;
    format.mBytesPerPacket = sizeof(Float32);
    format.mFramesPerPacket = 1;
    format.mBytesPerFrame = sizeof(Float32);
    format.mChannelsPerFrame = kNumberOfChannels;
    format.mBitsPerChannel = 8 * sizeof(Float32);
    return format;
}

static AudioStreamBasicDescription gCurrentFormat;

/* Sizes of fixed-size properties. */
#define kSize_AudioValueRange (sizeof(AudioValueRange))
#define kSize_ASBD (sizeof(AudioStreamBasicDescription))
#define kSize_ChannelLayout (offsetof(AudioChannelLayout, mChannelDescriptions) + (kNumberOfChannels * sizeof(AudioChannelDescription)))

static UInt32 channelLayoutSize(void)
{
    return (UInt32)(offsetof(AudioChannelLayout, mChannelDescriptions)
                    + (kNumberOfChannels * sizeof(AudioChannelDescription)));
}

/* ------------------------------------------------------------------------- */
/* IUnknown                                                                   */
/* ------------------------------------------------------------------------- */

static HRESULT EUTERPE_QueryInterface(void* inDriver, REFIID inUUID, LPVOID* outInterface)
{
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    if (outInterface == NULL) {
        return kAudioHardwareBadObjectError;
    }
    *outInterface = NULL;
    if (UUIDMatches(inUUID, IUnknownUUID) || UUIDMatches(inUUID, kAudioServerPlugInDriverInterfaceUUID)) {
        atomic_fetch_add(&driver->mRefCount, 1);
        *outInterface = driver;
        return kAudioHardwareNoError;
    }
    return E_NOINTERFACE;
}

static ULONG EUTERPE_AddRef(void* inDriver)
{
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    return atomic_fetch_add(&driver->mRefCount, 1) + 1;
}

static ULONG EUTERPE_Release(void* inDriver)
{
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    UInt32 previous = atomic_fetch_sub(&driver->mRefCount, 1);
    return previous - 1;
}

/* ------------------------------------------------------------------------- */
/* Lifecycle                                                                  */
/* ------------------------------------------------------------------------- */

static OSStatus EUTERPE_Initialize(AudioServerPlugInDriverRef inDriver, AudioServerPlugInHostRef inHost)
{
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    driver->mHost = inHost;
    driver->mSampleRate = kDefaultSampleRate;
    driver->mSeed = 0;
    driver->mHostTime = mach_absolute_time();
    driver->mIsAlive = 1;
    gCurrentFormat = makeFormat(driver->mSampleRate);
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_CreateDevice(AudioServerPlugInDriverRef inDriver, CFDictionaryRef inDescription, const AudioServerPlugInClientInfo* inClientInfo, AudioObjectID* outDeviceObjectID)
{
    (void)inDriver;
    (void)inDescription;
    (void)inClientInfo;
    /*
     * This plug-in publishes exactly one fixed device and refuses to create
     * additional ones; the host never needs CreateDevice for a static device.
     */
    if (outDeviceObjectID != NULL) {
        *outDeviceObjectID = 0;
    }
    return kAudioHardwareUnsupportedOperationError;
}

static OSStatus EUTERPE_DestroyDevice(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID)
{
    (void)inDriver;
    (void)inDeviceObjectID;
    return kAudioHardwareUnsupportedOperationError;
}

static OSStatus EUTERPE_AddDeviceClient(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, const AudioServerPlugInClientInfo* inClientInfo)
{
    (void)inDriver;
    (void)inDeviceObjectID;
    (void)inClientInfo;
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_RemoveDeviceClient(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, const AudioServerPlugInClientInfo* inClientInfo)
{
    (void)inDriver;
    (void)inDeviceObjectID;
    (void)inClientInfo;
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_PerformDeviceConfigurationChange(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt64 inChangeAction, void* inChangeInfo)
{
    (void)inDriver;
    (void)inChangeAction;
    (void)inChangeInfo;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    /* No configuration action is ever requested for this fixed device. */
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_AbortDeviceConfigurationChange(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt64 inChangeAction, void* inChangeInfo)
{
    (void)inDriver;
    (void)inDeviceObjectID;
    (void)inChangeAction;
    (void)inChangeInfo;
    return kAudioHardwareNoError;
}

/* ------------------------------------------------------------------------- */
/* Property queries                                                           */
/* ------------------------------------------------------------------------- */

static Boolean EUTERPE_HasProperty(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress)
{
    (void)inDriver;
    (void)inClientProcessID;
    if (inAddress == NULL) {
        return false;
    }
    const AudioObjectPropertySelector selector = inAddress->mSelector;

    /* Properties every object answers. */
    if (selector == kAudioObjectPropertyBaseClass || selector == kAudioObjectPropertyClass || selector == kAudioObjectPropertyOwner) {
        return inObjectID == kObjectID_PlugIn || inObjectID == kObjectID_Device
               || inObjectID == kObjectID_Stream_Output || inObjectID == kObjectID_Stream_Input;
    }

    switch (inObjectID) {
        case kObjectID_PlugIn:
            return selector == kAudioObjectPropertyManufacturer
                   || selector == kAudioObjectPropertyOwnedObjects;

        case kObjectID_Device:
            switch (selector) {
                case kAudioObjectPropertyName:
                case kAudioObjectPropertyManufacturer:
                case kAudioObjectPropertyOwnedObjects:
                case kAudioObjectPropertyControlList:
                case kAudioDevicePropertyDeviceUID:
                case kAudioDevicePropertyModelUID:
                case kAudioDevicePropertyTransportType:
                case kAudioDevicePropertyRelatedDevices:
                case kAudioDevicePropertyClockDomain:
                case kAudioDevicePropertyDeviceIsAlive:
                case kAudioDevicePropertyDeviceIsRunning:
                case kAudioDevicePropertyDeviceCanBeDefaultDevice:
                case kAudioDevicePropertyDeviceCanBeDefaultSystemDevice:
                case kAudioDevicePropertyLatency:
                case kAudioDevicePropertyStreams:
                case kAudioDevicePropertySafetyOffset:
                case kAudioDevicePropertyNominalSampleRate:
                case kAudioDevicePropertyAvailableNominalSampleRates:
                case kAudioDevicePropertyPreferredChannelsForStereo:
                case kAudioDevicePropertyPreferredChannelLayout:
                case kAudioDevicePropertyZeroTimeStampPeriod:
                case kAudioDevicePropertyStreamConfiguration:
                    return true;
                default:
                    return false;
            }

        case kObjectID_Stream_Output:
        case kObjectID_Stream_Input:
            switch (selector) {
                case kAudioObjectPropertyName:
                case kAudioObjectPropertyOwnedObjects:
                case kAudioStreamPropertyIsActive:
                case kAudioStreamPropertyDirection:
                case kAudioStreamPropertyTerminalType:
                case kAudioStreamPropertyStartingChannel:
                case kAudioStreamPropertyLatency:
                case kAudioStreamPropertyVirtualFormat:
                case kAudioStreamPropertyAvailableVirtualFormats:
                case kAudioStreamPropertyPhysicalFormat:
                case kAudioStreamPropertyAvailablePhysicalFormats:
                    return true;
                default:
                    return false;
            }

        default:
            return false;
    }
}

static OSStatus EUTERPE_IsPropertySettable(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, Boolean* outIsSettable)
{
    (void)inDriver;
    (void)inClientProcessID;
    if (outIsSettable == NULL || inAddress == NULL) {
        return kAudioHardwareBadObjectError;
    }
    Boolean settable = false;
    const AudioObjectPropertySelector selector = inAddress->mSelector;

    if (inObjectID == kObjectID_Device) {
        settable = (selector == kAudioDevicePropertyNominalSampleRate);
    } else if (inObjectID == kObjectID_Stream_Output || inObjectID == kObjectID_Stream_Input) {
        /* The format follows the device rate, so it is reported as settable but
         * only accepts the formats the device already advertises. */
        settable = (selector == kAudioStreamPropertyVirtualFormat || selector == kAudioStreamPropertyPhysicalFormat);
    }
    *outIsSettable = settable;
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_GetPropertyDataSize(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, UInt32 inQualifierDataSize, const void* inQualifierData, UInt32* outDataSize)
{
    (void)inDriver;
    (void)inClientProcessID;
    (void)inQualifierDataSize;
    (void)inQualifierData;
    if (outDataSize == NULL || inAddress == NULL) {
        return kAudioHardwareBadObjectError;
    }
    const AudioObjectPropertySelector selector = inAddress->mSelector;

    if (selector == kAudioObjectPropertyBaseClass || selector == kAudioObjectPropertyClass) {
        *outDataSize = sizeof(AudioClassID);
        return kAudioHardwareNoError;
    }
    if (selector == kAudioObjectPropertyOwner) {
        *outDataSize = sizeof(AudioObjectID);
        return kAudioHardwareNoError;
    }

    switch (inObjectID) {
        case kObjectID_PlugIn:
            if (selector == kAudioObjectPropertyManufacturer) { *outDataSize = sizeof(CFStringRef); return kAudioHardwareNoError; }
            if (selector == kAudioObjectPropertyOwnedObjects) { *outDataSize = sizeof(AudioObjectID); return kAudioHardwareNoError; }
            return kAudioHardwareUnknownPropertyError;

        case kObjectID_Device:
            switch (selector) {
                case kAudioObjectPropertyName:
                case kAudioObjectPropertyManufacturer:
                case kAudioDevicePropertyDeviceUID:
                case kAudioDevicePropertyModelUID:
                    *outDataSize = sizeof(CFStringRef);
                    return kAudioHardwareNoError;
                case kAudioObjectPropertyOwnedObjects:
                case kAudioDevicePropertyRelatedDevices:
                case kAudioDevicePropertyStreams:
                    *outDataSize = 2 * sizeof(AudioObjectID);
                    return kAudioHardwareNoError;
                case kAudioObjectPropertyControlList:
                    *outDataSize = 0;
                    return kAudioHardwareNoError;
                case kAudioDevicePropertyTransportType:
                case kAudioDevicePropertyClockDomain:
                case kAudioDevicePropertyDeviceIsAlive:
                case kAudioDevicePropertyDeviceIsRunning:
                case kAudioDevicePropertyDeviceCanBeDefaultDevice:
                case kAudioDevicePropertyDeviceCanBeDefaultSystemDevice:
                case kAudioDevicePropertyLatency:
                case kAudioDevicePropertySafetyOffset:
                case kAudioDevicePropertyZeroTimeStampPeriod:
                    *outDataSize = sizeof(UInt32);
                    return kAudioHardwareNoError;
                case kAudioDevicePropertyNominalSampleRate:
                    *outDataSize = sizeof(Float64);
                    return kAudioHardwareNoError;
                case kAudioDevicePropertyAvailableNominalSampleRates:
                    *outDataSize = 3 * kSize_AudioValueRange;
                    return kAudioHardwareNoError;
                case kAudioDevicePropertyPreferredChannelsForStereo:
                    *outDataSize = kNumberOfChannels * sizeof(UInt32);
                    return kAudioHardwareNoError;
                case kAudioDevicePropertyPreferredChannelLayout:
                    *outDataSize = channelLayoutSize();
                    return kAudioHardwareNoError;
                case kAudioDevicePropertyStreamConfiguration:
                    *outDataSize = (UInt32)(offsetof(AudioBufferList, mBuffers) + (sizeof(AudioBuffer)));
                    return kAudioHardwareNoError;
                default:
                    return kAudioHardwareUnknownPropertyError;
            }

        case kObjectID_Stream_Output:
        case kObjectID_Stream_Input:
            switch (selector) {
                case kAudioObjectPropertyName:
                    *outDataSize = sizeof(CFStringRef);
                    return kAudioHardwareNoError;
                case kAudioObjectPropertyOwnedObjects:
                    *outDataSize = 0;
                    return kAudioHardwareNoError;
                case kAudioStreamPropertyIsActive:
                case kAudioStreamPropertyDirection:
                case kAudioStreamPropertyTerminalType:
                case kAudioStreamPropertyStartingChannel:
                case kAudioStreamPropertyLatency:
                    *outDataSize = sizeof(UInt32);
                    return kAudioHardwareNoError;
                case kAudioStreamPropertyVirtualFormat:
                case kAudioStreamPropertyPhysicalFormat:
                    *outDataSize = kSize_ASBD;
                    return kAudioHardwareNoError;
                case kAudioStreamPropertyAvailableVirtualFormats:
                case kAudioStreamPropertyAvailablePhysicalFormats:
                    *outDataSize = 3 * kSize_ASBD;
                    return kAudioHardwareNoError;
                default:
                    return kAudioHardwareUnknownPropertyError;
            }

        default:
            return kAudioHardwareBadObjectError;
    }
}

/* Fill a fixed-size value into the caller's buffer with the usual size check. */
#define COPY_FIXED(value) \
    do { \
        UInt32 needed = (UInt32)sizeof(value); \
        if (inDataSize < needed) { return kAudioHardwareBadPropertySizeError; } \
        memcpy(outData, &(value), needed); \
        *outDataSize = needed; \
        return kAudioHardwareNoError; \
    } while (0)

static OSStatus EUTERPE_GetPropertyData(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, UInt32 inQualifierDataSize, const void* inQualifierData, UInt32 inDataSize, UInt32* outDataSize, void* outData)
{
    (void)inClientProcessID;
    (void)inQualifierDataSize;
    (void)inQualifierData;
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    if (inAddress == NULL || outDataSize == NULL || outData == NULL) {
        return kAudioHardwareBadObjectError;
    }
    *outDataSize = 0;
    const AudioObjectPropertySelector selector = inAddress->mSelector;

    /* Universal object properties. */
    if (selector == kAudioObjectPropertyBaseClass) {
        AudioClassID base;
        if (inObjectID == kObjectID_PlugIn) base = kAudioObjectClassID;
        else if (inObjectID == kObjectID_Device) base = kAudioObjectClassID;
        else if (inObjectID == kObjectID_Stream_Output || inObjectID == kObjectID_Stream_Input) base = kAudioObjectClassID;
        else return kAudioHardwareBadObjectError;
        COPY_FIXED(base);
    }
    if (selector == kAudioObjectPropertyClass) {
        AudioClassID cls;
        if (inObjectID == kObjectID_PlugIn) cls = kAudioPlugInClassID;
        else if (inObjectID == kObjectID_Device) cls = kAudioDeviceClassID;
        else if (inObjectID == kObjectID_Stream_Output || inObjectID == kObjectID_Stream_Input) cls = kAudioStreamClassID;
        else return kAudioHardwareBadObjectError;
        COPY_FIXED(cls);
    }
    if (selector == kAudioObjectPropertyOwner) {
        AudioObjectID owner;
        if (inObjectID == kObjectID_PlugIn) owner = kAudioObjectUnknown;
        else if (inObjectID == kObjectID_Device) owner = kObjectID_PlugIn;
        else if (inObjectID == kObjectID_Stream_Output || inObjectID == kObjectID_Stream_Input) owner = kObjectID_Device;
        else return kAudioHardwareBadObjectError;
        COPY_FIXED(owner);
    }

    switch (inObjectID) {
        case kObjectID_PlugIn:
            if (selector == kAudioObjectPropertyManufacturer) {
                CFStringRef value = CFSTR(kDevice_Manufacturer);
                if (inDataSize < sizeof(value)) return kAudioHardwareBadPropertySizeError;
                memcpy(outData, &value, sizeof(value));
                *outDataSize = sizeof(value);
                return kAudioHardwareNoError;
            }
            if (selector == kAudioObjectPropertyOwnedObjects) {
                AudioObjectID value = kObjectID_Device;
                COPY_FIXED(value);
            }
            return kAudioHardwareUnknownPropertyError;

        case kObjectID_Device:
            switch (selector) {
                case kAudioObjectPropertyName: {
                    CFStringRef value = CFSTR(kDevice_Name);
                    if (inDataSize < sizeof(value)) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, &value, sizeof(value));
                    *outDataSize = sizeof(value);
                    return kAudioHardwareNoError;
                }
                case kAudioObjectPropertyManufacturer: {
                    CFStringRef value = CFSTR(kDevice_Manufacturer);
                    if (inDataSize < sizeof(value)) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, &value, sizeof(value));
                    *outDataSize = sizeof(value);
                    return kAudioHardwareNoError;
                }
                case kAudioDevicePropertyDeviceUID: {
                    CFStringRef value = CFSTR(kDevice_UID);
                    if (inDataSize < sizeof(value)) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, &value, sizeof(value));
                    *outDataSize = sizeof(value);
                    return kAudioHardwareNoError;
                }
                case kAudioDevicePropertyModelUID: {
                    CFStringRef value = CFSTR(kDevice_ModelUID);
                    if (inDataSize < sizeof(value)) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, &value, sizeof(value));
                    *outDataSize = sizeof(value);
                    return kAudioHardwareNoError;
                }
                case kAudioObjectPropertyOwnedObjects: {
                    AudioObjectID value[2] = { kObjectID_Stream_Output, kObjectID_Stream_Input };
                    UInt32 needed = 2 * sizeof(AudioObjectID);
                    if (inDataSize < needed) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, value, needed);
                    *outDataSize = needed;
                    return kAudioHardwareNoError;
                }
                case kAudioObjectPropertyControlList:
                    *outDataSize = 0;
                    return kAudioHardwareNoError;
                case kAudioDevicePropertyTransportType: {
                    UInt32 value = kAudioDeviceTransportTypeVirtual;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyRelatedDevices: {
                    AudioObjectID value = kObjectID_Device;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyClockDomain: {
                    UInt32 value = 0;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyDeviceIsAlive: {
                    UInt32 value = driver->mIsAlive;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyDeviceIsRunning: {
                    UInt32 value = atomic_load(&driver->mRunning);
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyDeviceCanBeDefaultDevice:
                case kAudioDevicePropertyDeviceCanBeDefaultSystemDevice: {
                    UInt32 value = 1;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyLatency:
                case kAudioDevicePropertySafetyOffset: {
                    UInt32 value = 0;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyStreams: {
                    AudioObjectID value;
                    if (inAddress->mScope == kAudioObjectPropertyScopeInput) {
                        value = kObjectID_Stream_Input;
                    } else if (inAddress->mScope == kAudioObjectPropertyScopeOutput) {
                        value = kObjectID_Stream_Output;
                    } else {
                        return kAudioHardwareUnknownPropertyError;
                    }
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyNominalSampleRate: {
                    Float64 value = driver->mSampleRate;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyAvailableNominalSampleRates: {
                    AudioValueRange value[3] = {
                        { kMinSampleRate, kMinSampleRate },
                        { kDefaultSampleRate, kDefaultSampleRate },
                        { kMaxSampleRate, kMaxSampleRate }
                    };
                    UInt32 needed = sizeof(value);
                    if (inDataSize < needed) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, value, needed);
                    *outDataSize = needed;
                    return kAudioHardwareNoError;
                }
                case kAudioDevicePropertyPreferredChannelsForStereo: {
                    UInt32 value[2] = { 1, 2 };
                    UInt32 needed = sizeof(value);
                    if (inDataSize < needed) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, value, needed);
                    *outDataSize = needed;
                    return kAudioHardwareNoError;
                }
                case kAudioDevicePropertyPreferredChannelLayout: {
                    if (inDataSize < channelLayoutSize()) return kAudioHardwareBadPropertySizeError;
                    AudioChannelLayout* layout = (AudioChannelLayout*)outData;
                    memset(layout, 0, channelLayoutSize());
                    layout->mChannelLayoutTag = kAudioChannelLayoutTag_Stereo;
                    layout->mChannelBitmap = 0;
                    layout->mNumberChannelDescriptions = 0;
                    *outDataSize = channelLayoutSize();
                    return kAudioHardwareNoError;
                }
                case kAudioDevicePropertyZeroTimeStampPeriod: {
                    UInt32 value = kZeroTimeStampPeriod;
                    COPY_FIXED(value);
                }
                case kAudioDevicePropertyStreamConfiguration: {
                    UInt32 needed = (UInt32)(offsetof(AudioBufferList, mBuffers) + sizeof(AudioBuffer));
                    if (inDataSize < needed) return kAudioHardwareBadPropertySizeError;
                    AudioBufferList* list = (AudioBufferList*)outData;
                    list->mNumberBuffers = 1;
                    list->mBuffers[0].mNumberChannels = kNumberOfChannels;
                    list->mBuffers[0].mDataByteSize = kNumberOfChannels * sizeof(Float32);
                    list->mBuffers[0].mData = NULL;
                    *outDataSize = needed;
                    return kAudioHardwareNoError;
                }
                default:
                    return kAudioHardwareUnknownPropertyError;
            }

        case kObjectID_Stream_Output:
        case kObjectID_Stream_Input:
            switch (selector) {
                case kAudioObjectPropertyName: {
                    CFStringRef value = CFSTR("EUTERPE Virtual Stream");
                    if (inDataSize < sizeof(value)) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, &value, sizeof(value));
                    *outDataSize = sizeof(value);
                    return kAudioHardwareNoError;
                }
                case kAudioObjectPropertyOwnedObjects:
                    *outDataSize = 0;
                    return kAudioHardwareNoError;
                case kAudioStreamPropertyIsActive: {
                    UInt32 value = 1;
                    COPY_FIXED(value);
                }
                case kAudioStreamPropertyDirection: {
                    UInt32 value = (inObjectID == kObjectID_Stream_Input) ? 1 : 0;
                    COPY_FIXED(value);
                }
                case kAudioStreamPropertyTerminalType: {
                    UInt32 value = (inObjectID == kObjectID_Stream_Input)
                                       ? kAudioStreamTerminalTypeMicrophone
                                       : kAudioStreamTerminalTypeSpeaker;
                    COPY_FIXED(value);
                }
                case kAudioStreamPropertyStartingChannel: {
                    UInt32 value = 1;
                    COPY_FIXED(value);
                }
                case kAudioStreamPropertyLatency: {
                    UInt32 value = 0;
                    COPY_FIXED(value);
                }
                case kAudioStreamPropertyVirtualFormat:
                case kAudioStreamPropertyPhysicalFormat: {
                    if (inDataSize < kSize_ASBD) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, &gCurrentFormat, kSize_ASBD);
                    *outDataSize = kSize_ASBD;
                    return kAudioHardwareNoError;
                }
                case kAudioStreamPropertyAvailableVirtualFormats:
                case kAudioStreamPropertyAvailablePhysicalFormats: {
                    AudioStreamRangedDescription value[3];
                    const Float64 rates[3] = { kMinSampleRate, kDefaultSampleRate, kMaxSampleRate };
                    for (int i = 0; i < 3; ++i) {
                        value[i].mFormat = makeFormat(rates[i]);
                        value[i].mSampleRateRange.mMinimum = rates[i];
                        value[i].mSampleRateRange.mMaximum = rates[i];
                    }
                    UInt32 needed = sizeof(value);
                    if (inDataSize < needed) return kAudioHardwareBadPropertySizeError;
                    memcpy(outData, value, needed);
                    *outDataSize = needed;
                    return kAudioHardwareNoError;
                }
                default:
                    return kAudioHardwareUnknownPropertyError;
            }

        default:
            return kAudioHardwareBadObjectError;
    }
}

static OSStatus EUTERPE_SetPropertyData(AudioServerPlugInDriverRef inDriver, AudioObjectID inObjectID, pid_t inClientProcessID, const AudioObjectPropertyAddress* inAddress, UInt32 inQualifierDataSize, const void* inQualifierData, UInt32 inDataSize, const void* inData)
{
    (void)inClientProcessID;
    (void)inQualifierDataSize;
    (void)inQualifierData;
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    if (inAddress == NULL || inData == NULL) {
        return kAudioHardwareBadObjectError;
    }
    const AudioObjectPropertySelector selector = inAddress->mSelector;

    if (inObjectID == kObjectID_Device && selector == kAudioDevicePropertyNominalSampleRate) {
        if (inDataSize < sizeof(Float64)) {
            return kAudioHardwareBadPropertySizeError;
        }
        Float64 rate = *(const Float64*)inData;
        if (rate < kMinSampleRate || rate > kMaxSampleRate) {
            return kAudioHardwareBadPropertySizeError;
        }
        driver->mSampleRate = rate;
        gCurrentFormat = makeFormat(rate);
        driver->mSeed += 1;
        if (driver->mHost != NULL) {
            AudioObjectPropertyAddress changed = { kAudioDevicePropertyNominalSampleRate, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain };
            driver->mHost->PropertiesChanged(driver->mHost, kObjectID_Device, 1, &changed);
        }
        return kAudioHardwareNoError;
    }

    if ((inObjectID == kObjectID_Stream_Output || inObjectID == kObjectID_Stream_Input)
        && (selector == kAudioStreamPropertyVirtualFormat || selector == kAudioStreamPropertyPhysicalFormat)) {
        if (inDataSize < kSize_ASBD) {
            return kAudioHardwareBadPropertySizeError;
        }
        const AudioStreamBasicDescription* format = (const AudioStreamBasicDescription*)inData;
        if (format->mSampleRate < kMinSampleRate || format->mSampleRate > kMaxSampleRate) {
            return kAudioHardwareBadPropertySizeError;
        }
        if (format->mFormatID != kAudioFormatLinearPCM || format->mChannelsPerFrame != kNumberOfChannels) {
            return kAudioHardwareBadPropertySizeError;
        }
        gCurrentFormat = *format;
        driver->mSampleRate = format->mSampleRate;
        return kAudioHardwareNoError;
    }

    return kAudioHardwareUnknownPropertyError;
}

/* ------------------------------------------------------------------------- */
/* IO                                                                         */
/* ------------------------------------------------------------------------- */

static OSStatus EUTERPE_StartIO(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID)
{
    (void)inClientID;
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    if (atomic_fetch_add(&driver->mStartCount, 1) == 0) {
        atomic_store(&driver->mRunning, 1);
        if (driver->mHost != NULL) {
            AudioObjectPropertyAddress changed = { kAudioDevicePropertyDeviceIsRunning, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain };
            driver->mHost->PropertiesChanged(driver->mHost, kObjectID_Device, 1, &changed);
        }
    }
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_StopIO(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID)
{
    (void)inClientID;
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    UInt32 remaining = atomic_fetch_sub(&driver->mStartCount, 1);
    if (remaining <= 1) {
        atomic_store(&driver->mStartCount, 0);
        atomic_store(&driver->mRunning, 0);
        atomic_store(&driver->mReadFrame, atomic_load(&driver->mWriteFrame));
        if (driver->mHost != NULL) {
            AudioObjectPropertyAddress changed = { kAudioDevicePropertyDeviceIsRunning, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain };
            driver->mHost->PropertiesChanged(driver->mHost, kObjectID_Device, 1, &changed);
        }
    }
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_GetZeroTimeStamp(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, Float64* outSampleTime, UInt64* outHostTime, UInt64* outSeed)
{
    (void)inClientID;
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    /* A free-running clock derived from the host clock, anchored at the last
     * sample-rate change so a seed bump forces clients to resynchronise. */
    static mach_timebase_info_data_t sTimebase = { 0, 0 };
    if (sTimebase.denom == 0) {
        mach_timebase_info(&sTimebase);
    }
    UInt64 now = mach_absolute_time();
    UInt64 elapsedNanos = (now - driver->mHostTime) * sTimebase.numer / sTimebase.denom;
    Float64 elapsedSeconds = (Float64)elapsedNanos / 1000000000.0;
    Float64 period = (Float64)kZeroTimeStampPeriod / driver->mSampleRate;
    if (period <= 0.0) {
        period = (Float64)kZeroTimeStampPeriod / kDefaultSampleRate;
    }
    Float64 periods = elapsedSeconds / period;
    Float64 wholePeriods = periods - (Float64)((UInt64)periods);
    *outSampleTime = wholePeriods * (Float64)kZeroTimeStampPeriod;
    *outHostTime = driver->mHostTime + (UInt64)(wholePeriods * period * 1000000000.0 * (Float64)sTimebase.denom / (Float64)sTimebase.numer);
    *outSeed = driver->mSeed;
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_WillDoIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, UInt32 inOperationID, Boolean* outWillDo, Boolean* outWillDoInPlace)
{
    (void)inDriver;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    (void)inClientID;
    Boolean willDo = false;
    Boolean inPlace = true;
    switch (inOperationID) {
        case kAudioServerPlugInIOOperationReadInput:
        case kAudioServerPlugInIOOperationWriteMix:
            willDo = true;
            inPlace = true;
            break;
        default:
            /* Convert, mix and timestamps are handled by the host. */
            willDo = false;
            inPlace = true;
            break;
    }
    if (outWillDo != NULL) *outWillDo = willDo;
    if (outWillDoInPlace != NULL) *outWillDoInPlace = inPlace;
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_BeginIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, UInt32 inOperationID, UInt32 inIOBufferFrameSize, const AudioServerPlugInIOCycleInfo* inIOCycleInfo)
{
    (void)inDriver;
    (void)inClientID;
    (void)inOperationID;
    (void)inIOBufferFrameSize;
    (void)inIOCycleInfo;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_DoIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, AudioObjectID inStreamObjectID, UInt32 inClientID, UInt32 inOperationID, UInt32 inIOBufferFrameSize, const AudioServerPlugInIOCycleInfo* inIOCycleInfo, void* ioMainBuffer, void* ioSecondaryBuffer)
{
    (void)inClientID;
    (void)inIOCycleInfo;
    (void)ioSecondaryBuffer;
    EUTERPEVirtualAudioDevice* driver = (EUTERPEVirtualAudioDevice*)inDriver;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    Float32** buffer = (Float32**)ioMainBuffer;
    if (buffer == NULL || buffer[0] == NULL) {
        return kAudioHardwareNoError;
    }

    const UInt64 writeFrame = atomic_load(&driver->mWriteFrame);
    const UInt64 readFrame = atomic_load(&driver->mReadFrame);

    if (inOperationID == kAudioServerPlugInIOOperationWriteMix
        && inStreamObjectID == kObjectID_Stream_Output) {
        /* An application rendered audio into the device: store it for capture. */
        for (UInt32 i = 0; i < inIOBufferFrameSize; ++i) {
            UInt64 index = (writeFrame + i) & kRingMask;
            driver->mRingLeft[index] = buffer[0][i];
            driver->mRingRight[index] = (buffer[1] != NULL) ? buffer[1][i] : buffer[0][i];
        }
        atomic_store(&driver->mWriteFrame, writeFrame + inIOBufferFrameSize);
        /* Drop the oldest frames if the consumer fell too far behind. */
        UInt64 newest = writeFrame + inIOBufferFrameSize;
        UInt64 oldestAllowed = (newest > kRingFrames) ? (newest - kRingFrames) : 0;
        if (readFrame < oldestAllowed) {
            atomic_store(&driver->mReadFrame, oldestAllowed);
        }
        return kAudioHardwareNoError;
    }

    if (inOperationID == kAudioServerPlugInIOOperationReadInput
        && inStreamObjectID == kObjectID_Stream_Input) {
        /* An application captured from the device: hand back the looped audio. */
        UInt64 available = writeFrame - readFrame;
        for (UInt32 i = 0; i < inIOBufferFrameSize; ++i) {
            if ((UInt64)i < available) {
                UInt64 index = (readFrame + i) & kRingMask;
                buffer[0][i] = driver->mRingLeft[index];
                if (buffer[1] != NULL) buffer[1][i] = driver->mRingRight[index];
            } else {
                buffer[0][i] = 0.0f;
                if (buffer[1] != NULL) buffer[1][i] = 0.0f;
            }
        }
        UInt64 consumed = (available < inIOBufferFrameSize) ? available : inIOBufferFrameSize;
        atomic_store(&driver->mReadFrame, readFrame + consumed);
        return kAudioHardwareNoError;
    }

    return kAudioHardwareNoError;
}

static OSStatus EUTERPE_EndIOOperation(AudioServerPlugInDriverRef inDriver, AudioObjectID inDeviceObjectID, UInt32 inClientID, UInt32 inOperationID, UInt32 inIOBufferFrameSize, const AudioServerPlugInIOCycleInfo* inIOCycleInfo)
{
    (void)inDriver;
    (void)inClientID;
    (void)inOperationID;
    (void)inIOBufferFrameSize;
    (void)inIOCycleInfo;
    if (inDeviceObjectID != kObjectID_Device) {
        return kAudioHardwareBadObjectError;
    }
    return kAudioHardwareNoError;
}

/* ------------------------------------------------------------------------- */
/* Plug-in initialisation                                                     */
/* ------------------------------------------------------------------------- */

/*
 * Runs when the bundle is loaded, before the host asks for the factory. The
 * static object is wired to its vtable and the loopback ring is allocated.
 */
__attribute__((constructor))
static void EUTERPEVirtualAudioDevice_Setup(void)
{
    gDriver.mInterface = &gDriverInterface;
    atomic_store(&gDriver.mRefCount, 1);
    atomic_store(&gDriver.mRunning, 0);
    atomic_store(&gDriver.mStartCount, 0);
    atomic_store(&gDriver.mWriteFrame, 0);
    atomic_store(&gDriver.mReadFrame, 0);
    gDriver.mSampleRate = kDefaultSampleRate;
    gDriver.mHostTime = mach_absolute_time();
    gDriver.mSeed = 0;
    gDriver.mIsAlive = 1;
    gDriver.mRingLeft = (float*)calloc(kRingFrames, sizeof(float));
    gDriver.mRingRight = (float*)calloc(kRingFrames, sizeof(float));
    if (gDriver.mRingLeft == NULL || gDriver.mRingRight == NULL) {
        gDriver.mIsAlive = 0;
    }
    gCurrentFormat = makeFormat(kDefaultSampleRate);
}

__attribute__((destructor))
static void EUTERPEVirtualAudioDevice_Teardown(void)
{
    free(gDriver.mRingLeft);
    free(gDriver.mRingRight);
    gDriver.mRingLeft = NULL;
    gDriver.mRingRight = NULL;
}
