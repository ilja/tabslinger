// Windows and Linux: no native menus and no printing. The window draws its own menu bar there.
#if defined(__linux__)
#define _POSIX_C_SOURCE 200809L
#include <unistd.h>
#endif

#include "kit_native.h"

void ts_kit_start(void) {}
void ts_kit_attach(uint64_t host) { (void)host; }
uint32_t ts_kit_set_menus(const uint8_t *lines, uint64_t len) { (void)lines; (void)len; return 1u; }
uint64_t ts_kit_take_file(uint8_t *out, uint64_t cap) { (void)out; (void)cap; return 0u; }
uint32_t ts_kit_system_is_dark(void) { return 0u; }
void ts_kit_set_file(uint64_t host, const uint8_t *path, uint64_t len) { (void)host; (void)path; (void)len; }
uint32_t ts_kit_print_pdf(const uint8_t *pdf, uint64_t len, const uint8_t *name, uint64_t name_len, double width, double height) {
    (void)pdf; (void)len; (void)name; (void)name_len; (void)width; (void)height;
    return TS_PRINT_UNSUPPORTED;
}
void ts_kit_set_edited(uint64_t host, uint32_t edited) { (void)host; (void)edited; }

void ts_kit_set_movable(uint64_t host, uint32_t movable) { (void)host; (void)movable; }

void ts_kit_take_keys(uint64_t host) { (void)host; }

uint64_t ts_kit_program_path(uint8_t *out, uint64_t cap) {
#if defined(__linux__)
    ssize_t len = readlink("/proc/self/exe", (char *)out, (size_t)cap);
    return len > 0 && (uint64_t)len < cap ? (uint64_t)len : 0u;
#else
    (void)out; (void)cap;
    return 0u;
#endif
}
