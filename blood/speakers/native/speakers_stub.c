// No sound on this system yet: opening the speakers says so, and the rest is never reached.
#include "speakers.h"

#include <string.h>

uint64_t ts_speakers_open(ts_render render, uint32_t frames, uint32_t *rate, uint8_t *fault, size_t fault_len) {
    (void)render, (void)frames, (void)rate;
    static const char words[] = "TabSlinger has no sound on this system yet";
    size_t len = sizeof words < fault_len ? sizeof words : fault_len;
    memcpy(fault, words, len);
    if (len > 0) fault[len - 1] = 0;
    return 0;
}

int32_t ts_speakers_start(uint64_t speakers, uint64_t context) { (void)speakers, (void)context; return 2; }
void ts_speakers_rest(uint64_t speakers) { (void)speakers; }
void ts_speakers_close(uint64_t speakers) { (void)speakers; }
uint64_t ts_speakers_latency(uint64_t speakers) { (void)speakers; return 0; }
int32_t ts_speakers_check(uint64_t speakers) { (void)speakers; return 2; }
uint64_t ts_speakers_calls(uint64_t speakers, uint64_t *longest) { (void)speakers; *longest = 0; return 0; }

#ifdef _WIN32
// Tests drive only where there are threads of POSIX.
size_t ts_speakers_drive(ts_render render, uint64_t context, uint32_t frames, uint64_t *took, size_t blocks) {
    (void)render, (void)context, (void)frames, (void)took, (void)blocks;
    return 0;
}
#endif
