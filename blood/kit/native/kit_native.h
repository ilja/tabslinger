// What `native.blood` asks of the Mac. `kit_mac.m` does it; `kit_stub.c` does nothing elsewhere.
#ifndef TS_KIT_NATIVE_H
#define TS_KIT_NATIVE_H

#include <stdint.h>

// Event kinds in the window's queue, beside those of Blood's `ui`.
#define TS_EV_MENU       0x5401u  // a: the item's id
#define TS_EV_APPEARANCE 0x5402u  // a: 1 when the system turned dark
#define TS_EV_FILES      0x5403u  // files wait: take them with ts_kit_take_file
#define TS_EV_SESSION    0x5404u  // the system logs out or shuts down
#define TS_EV_FULL       0x5405u  // a: 1 as the window goes full screen, 0 as it comes back

// Flags of a menu item.
#define TS_ITEM_DISABLED   1u
#define TS_ITEM_CHECKED    2u
#define TS_ITEM_KEYS_FIRST 4u

// Modifiers of a shortcut.
#define TS_MOD_CMD   1u
#define TS_MOD_SHIFT 2u
#define TS_MOD_ALT   4u
#define TS_MOD_CTRL  8u

// Listens for opened files, the appearance and the end of the session. Call it before the first
// window opens, or the file the app was started with is lost.
void ts_kit_start(void);
// Sends the events to `host`, a handle of Blood's `ui`, and lets files be dropped on its window.
void ts_kit_attach(uint64_t host);
// Builds the menu bar from one line for each entry; `native.blood` describes them. 0 is a line
// that cannot be read, and leaves the bar as it was.
uint32_t ts_kit_set_menus(const uint8_t *lines, uint64_t len);
// Copies the next opened file's path to `out` and returns its length, 0 when there is none. One
// longer than `cap` stays, and only its length comes back.
uint64_t ts_kit_take_file(uint8_t *out, uint64_t cap);
uint32_t ts_kit_system_is_dark(void);
// The file behind the window; none when `len` is 0.
void ts_kit_set_file(uint64_t host, const uint8_t *path, uint64_t len);
void ts_kit_set_edited(uint64_t host, uint32_t edited);
// Whether the title bar moves the window, and zooms it for two clicks. While it does, no click there
// reaches the window.
void ts_kit_set_movable(uint64_t host, uint32_t movable);
// Gives the window the keyboard. AppKit gives it to no window when a panel closes.
void ts_kit_take_keys(uint64_t host);

// Copies the path of the running program to `out` and returns its length; 0 when it is not known or
// longer than `cap`.
uint64_t ts_kit_program_path(uint8_t *out, uint64_t cap);

// What became of a print.
#define TS_PRINT_SUBMITTED   0u
#define TS_PRINT_CANCELLED   1u
#define TS_PRINT_UNSUPPORTED 2u
#define TS_PRINT_UNREADABLE  3u
#define TS_PRINT_FAILED      4u

// Shows the print panel for a PDF on paper of `width` by `height` points, and returns when it is
// closed. Off the main thread there is no printing.
uint32_t ts_kit_print_pdf(const uint8_t *pdf, uint64_t len, const uint8_t *name, uint64_t name_len, double width, double height);

#endif
