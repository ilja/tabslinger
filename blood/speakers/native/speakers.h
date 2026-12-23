#ifndef TS_SPEAKERS_H
#define TS_SPEAKERS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// Writes the next samples, left and right in turn; `len` counts both. It is a function of Blood.
typedef void (*ts_render)(uint64_t context, float *out, size_t len);

// Calls `render`. False when it trapped: `out` is then silence, and `render` may not be called again
// with this context. A trap in Blood would else end the program.
bool ts_guarded_render(ts_render render, uint64_t context, float *out, size_t len);

// A stand-in for a device, for tests and measurements: calls `render` for `blocks` blocks of `frames`
// stereo samples on a thread of its own, one straight after the other, and puts the nanoseconds of
// each into `took`. Answers how many blocks came out, which is fewer after a trap.
size_t ts_speakers_drive(ts_render render, uint64_t context, uint32_t frames, uint64_t *took, size_t blocks);

// Opens the default device at its own rate; nothing plays yet. `frames` asks for a buffer of that
// size, or leaves the device's with 0. 0 when it fails, with the reason in `fault`.
uint64_t ts_speakers_open(ts_render render, uint32_t frames, uint32_t *rate, uint8_t *fault, size_t fault_len);
// Plays what `render` gives for `context`, after `open` or after `rest`. `check` tells when it failed.
void ts_speakers_start(uint64_t speakers, uint64_t context);
// Pauses the device. When it returns, `render` is not running and is not called.
void ts_speakers_rest(uint64_t speakers);
// Stops the sound and lets go of the device; `render` is not called any more.
void ts_speakers_close(uint64_t speakers);
// Nanoseconds from a callback to its samples leaving the device, as the last one said.
uint64_t ts_speakers_latency(uint64_t speakers);
// Follows the system to another default device. Call it now and then on the thread that opened the
// speakers. 0 while all is well, 1 when `render` trapped, 2 when there is no device any more, else
// the system's error.
int32_t ts_speakers_check(uint64_t speakers);
// How many callbacks there were, and the longest time one took in nanoseconds.
uint64_t ts_speakers_calls(uint64_t speakers, uint64_t *longest);

#endif
