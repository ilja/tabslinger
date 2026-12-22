// Windows and Linux: no native menus. The window draws its own menu bar there.
#include "kit_native.h"

void ts_kit_start(void) {}
void ts_kit_attach(uint64_t host) { (void)host; }
uint32_t ts_kit_set_menus(const uint8_t *lines, uint64_t len) { (void)lines; (void)len; return 1u; }
uint64_t ts_kit_take_file(uint8_t *out, uint64_t cap) { (void)out; (void)cap; return 0u; }
uint32_t ts_kit_system_is_dark(void) { return 0u; }
void ts_kit_set_file(uint64_t host, const uint8_t *path, uint64_t len) { (void)host; (void)path; (void)len; }
void ts_kit_set_edited(uint64_t host, uint32_t edited) { (void)host; (void)edited; }
