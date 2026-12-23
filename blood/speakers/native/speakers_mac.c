// The default output device through the unit of Core Audio that follows the system's choice of device.
#include "speakers.h"

#include <AudioToolbox/AudioToolbox.h>
#include <CoreAudio/CoreAudio.h>
#include <mach/mach_time.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// Samples rendered at a time for a device that is not stereo.
enum { BLOCK = 512, MOST_FRAMES = 4096 };
enum { TRAPPED = 1, NO_DEVICE = 2 };

struct speakers {
    AudioUnit unit;
    ts_render render;
    uint64_t context;
    double rate;
    uint32_t channels;
    bool plays;
    // Why the unit did not start; noErr when it did.
    OSStatus stuck;
    mach_timebase_info_data_t clock;
    // Nanoseconds the device takes after the time it names for a buffer.
    _Atomic uint64_t device_latency;
    _Atomic uint64_t latency;
    _Atomic uint64_t calls;
    _Atomic uint64_t longest;
    _Atomic bool trapped;
    // The system chose another device, or its form changed.
    _Atomic bool changed;
    float block[2 * BLOCK];
};

static uint64_t nanos(const struct speakers *s, uint64_t ticks) { return ticks * s->clock.numer / s->clock.denom; }

static AudioObjectPropertyAddress global(AudioObjectPropertySelector selector) {
    return (AudioObjectPropertyAddress){selector, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain};
}

static const AudioObjectPropertyAddress kDefaultDevice = {
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyElementMain};

static AudioDeviceID default_device(void) {
    AudioDeviceID device = kAudioObjectUnknown;
    UInt32 size = sizeof device;
    if (AudioObjectGetPropertyData(kAudioObjectSystemObject, &kDefaultDevice, 0, NULL, &size, &device) != noErr) return kAudioObjectUnknown;
    return device;
}

static uint32_t output_frames(AudioObjectID object, AudioObjectPropertySelector selector) {
    AudioObjectPropertyAddress at = {selector, kAudioObjectPropertyScopeOutput, kAudioObjectPropertyElementMain};
    UInt32 frames = 0;
    UInt32 size = sizeof frames;
    return AudioObjectGetPropertyData(object, &at, 0, NULL, &size, &frames) == noErr ? frames : 0;
}

// The latency of the device and of its first stream; the time a callback names already has the rest.
static uint64_t latency_of(AudioDeviceID device) {
    double rate = 0;
    UInt32 size = sizeof rate;
    AudioObjectPropertyAddress at = global(kAudioDevicePropertyNominalSampleRate);
    if (AudioObjectGetPropertyData(device, &at, 0, NULL, &size, &rate) != noErr || rate <= 0) return 0;
    uint32_t frames = output_frames(device, kAudioDevicePropertyLatency);
    AudioStreamID stream = kAudioObjectUnknown;
    AudioObjectPropertyAddress streams = {kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput, kAudioObjectPropertyElementMain};
    size = sizeof stream;
    if (AudioObjectGetPropertyData(device, &streams, 0, NULL, &size, &stream) == noErr && size == sizeof stream) {
        at = global(kAudioStreamPropertyLatency);
        UInt32 more = 0;
        size = sizeof more;
        if (AudioObjectGetPropertyData(stream, &at, 0, NULL, &size, &more) == noErr) frames += more;
    }
    return (uint64_t)((double)frames / rate * 1e9);
}

// Puts a stereo sample on the channels of one frame: mono gets both sides, more channels than two
// stay silent.
static void spread(const float *stereo, float *out, size_t frames, uint32_t channels) {
    if (channels == 1) {
        for (size_t i = 0; i < frames; i++) out[i] = (stereo[2 * i] + stereo[2 * i + 1]) * 0.5f;
        return;
    }
    for (size_t i = 0; i < frames; i++) {
        float *frame = out + i * channels;
        frame[0] = stereo[2 * i];
        frame[1] = stereo[2 * i + 1];
        for (uint32_t c = 2; c < channels; c++) frame[c] = 0.0f;
    }
}

static bool render_all(struct speakers *s, float *out, size_t frames) {
    if (s->channels == 2) return ts_guarded_render(s->render, s->context, out, 2 * frames);
    while (frames > 0) {
        size_t some = frames < BLOCK ? frames : BLOCK;
        if (!ts_guarded_render(s->render, s->context, s->block, 2 * some)) return false;
        spread(s->block, out, some, s->channels);
        out += some * s->channels;
        frames -= some;
    }
    return true;
}

// On the audio thread: nothing here allocates, locks or waits.
static OSStatus give_samples(void *context, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *at, UInt32 bus, UInt32 frames, AudioBufferList *list) {
    (void)bus;
    struct speakers *s = context;
    uint64_t start = mach_absolute_time();
    AudioBuffer *buffer = &list->mBuffers[0];
    size_t whole = (size_t)frames * s->channels * sizeof(float);
    if (buffer->mData == NULL || buffer->mDataByteSize < whole) return noErr;
    bool sounds = !atomic_load_explicit(&s->trapped, memory_order_relaxed);
    if (sounds && !render_all(s, buffer->mData, frames)) {
        atomic_store_explicit(&s->trapped, true, memory_order_release);
        sounds = false;
    }
    if (!sounds) {
        memset(buffer->mData, 0, whole);
        *flags |= kAudioUnitRenderAction_OutputIsSilence;
    }
    uint64_t ahead = (at->mFlags & kAudioTimeStampHostTimeValid) && at->mHostTime > start ? nanos(s, at->mHostTime - start) : 0;
    atomic_store_explicit(&s->latency, ahead + atomic_load_explicit(&s->device_latency, memory_order_relaxed), memory_order_relaxed);
    uint64_t took = nanos(s, mach_absolute_time() - start);
    if (took > atomic_load_explicit(&s->longest, memory_order_relaxed)) atomic_store_explicit(&s->longest, took, memory_order_relaxed);
    atomic_fetch_add_explicit(&s->calls, 1, memory_order_relaxed);
    return noErr;
}

static OSStatus device_changed(AudioObjectID object, UInt32 count, const AudioObjectPropertyAddress *at, void *context) {
    (void)object, (void)count, (void)at;
    atomic_store_explicit(&((struct speakers *)context)->changed, true, memory_order_release);
    return noErr;
}

// Sets the form of the samples: 32-bit floats at `rate`, as many channels as the device has.
static OSStatus take_form(struct speakers *s) {
    AudioStreamBasicDescription form = {0};
    UInt32 size = sizeof form;
    OSStatus status = AudioUnitGetProperty(s->unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, 0, &form, &size);
    if (status != noErr) return status;
    if (s->rate <= 0) s->rate = form.mSampleRate;
    s->channels = form.mChannelsPerFrame > 0 ? form.mChannelsPerFrame : 2;
    form = (AudioStreamBasicDescription){
        .mSampleRate = s->rate,
        .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagsNativeFloatPacked,
        .mBytesPerPacket = s->channels * 4,
        .mFramesPerPacket = 1,
        .mBytesPerFrame = s->channels * 4,
        .mChannelsPerFrame = s->channels,
        .mBitsPerChannel = 32,
    };
    status = AudioUnitSetProperty(s->unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 0, &form, sizeof form);
    if (status != noErr) return status;
    atomic_store(&s->device_latency, latency_of(default_device()));
    UInt32 most = MOST_FRAMES;
    AudioUnitSetProperty(s->unit, kAudioUnitProperty_MaximumFramesPerSlice, kAudioUnitScope_Global, 0, &most, sizeof most);
    return AudioUnitInitialize(s->unit);
}

static void say(uint8_t *fault, size_t len, const char *words) {
    if (len > 0) strlcpy((char *)fault, words, len);
}

uint64_t ts_speakers_open(ts_render render, uint32_t frames, uint32_t *rate, uint8_t *fault, size_t fault_len) {
    AudioDeviceID device = default_device();
    if (device == kAudioObjectUnknown) {
        say(fault, fault_len, "there is no output device");
        return 0;
    }
    AudioComponentDescription wanted = {kAudioUnitType_Output, kAudioUnitSubType_DefaultOutput, kAudioUnitManufacturer_Apple, 0, 0};
    AudioComponent found = AudioComponentFindNext(NULL, &wanted);
    struct speakers *s = calloc(1, sizeof *s);
    if (found == NULL || s == NULL) {
        free(s);
        say(fault, fault_len, "the system has no output unit");
        return 0;
    }
    s->render = render;
    mach_timebase_info(&s->clock);
    OSStatus status = AudioComponentInstanceNew(found, &s->unit);
    if (status == noErr) {
        if (frames > 0) {
            AudioObjectPropertyAddress at = global(kAudioDevicePropertyBufferFrameSize);
            AudioObjectSetPropertyData(device, &at, 0, NULL, sizeof frames, &frames);
        }
        AURenderCallbackStruct callback = {give_samples, s};
        status = AudioUnitSetProperty(s->unit, kAudioUnitProperty_SetRenderCallback, kAudioUnitScope_Input, 0, &callback, sizeof callback);
        if (status == noErr) status = take_form(s);
    }
    if (status != noErr) {
        char words[64];
        snprintf(words, sizeof words, "the output device gave error %d", (int)status);
        say(fault, fault_len, words);
        if (s->unit != NULL) AudioComponentInstanceDispose(s->unit);
        free(s);
        return 0;
    }
    AudioObjectAddPropertyListener(kAudioObjectSystemObject, &kDefaultDevice, device_changed, s);
    *rate = (uint32_t)(s->rate + 0.5);
    return (uint64_t)(uintptr_t)s;
}

static struct speakers *speakers_at(uint64_t handle) { return (struct speakers *)(uintptr_t)handle; }

// The unit goes to the new default device by itself, but keeps the number of channels.
static OSStatus follow_device(struct speakers *s) {
    if (!atomic_exchange_explicit(&s->changed, false, memory_order_acquire)) return noErr;
    if (default_device() == kAudioObjectUnknown) return NO_DEVICE;
    if (s->plays) AudioOutputUnitStop(s->unit);
    AudioUnitUninitialize(s->unit);
    OSStatus status = take_form(s);
    if (status == noErr && s->plays) status = AudioOutputUnitStart(s->unit);
    return status;
}

void ts_speakers_start(uint64_t handle, uint64_t context) {
    struct speakers *s = speakers_at(handle);
    if (s->plays) return;
    s->context = context;
    s->stuck = follow_device(s);
    if (s->stuck == noErr) s->stuck = AudioOutputUnitStart(s->unit);
    s->plays = s->stuck == noErr;
}

void ts_speakers_rest(uint64_t handle) {
    struct speakers *s = speakers_at(handle);
    if (s->plays) AudioOutputUnitStop(s->unit);
    s->plays = false;
}

void ts_speakers_close(uint64_t handle) {
    struct speakers *s = speakers_at(handle);
    AudioObjectRemovePropertyListener(kAudioObjectSystemObject, &kDefaultDevice, device_changed, s);
    ts_speakers_rest(handle);
    AudioUnitUninitialize(s->unit);
    AudioComponentInstanceDispose(s->unit);
    free(s);
}

uint64_t ts_speakers_latency(uint64_t handle) { return atomic_load_explicit(&speakers_at(handle)->latency, memory_order_relaxed); }

int32_t ts_speakers_check(uint64_t handle) {
    struct speakers *s = speakers_at(handle);
    if (atomic_load_explicit(&s->trapped, memory_order_acquire)) return TRAPPED;
    if (s->stuck == noErr) s->stuck = follow_device(s);
    return s->stuck;
}

uint64_t ts_speakers_calls(uint64_t handle, uint64_t *longest) {
    struct speakers *s = speakers_at(handle);
    *longest = atomic_load(&s->longest);
    return atomic_load(&s->calls);
}
