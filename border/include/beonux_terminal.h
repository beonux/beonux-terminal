/* SPDX-License-Identifier: MIT OR Apache-2.0 */
/*
 * The engine of the Beonux terminal for C and Swift. border/src/lib.rs says what each function does.
 *
 * - NULL is allowed everywhere and means "no terminal", "no bytes" or "no room".
 * - Text, runs and bytes are copied to a place of the caller. The function says how long all of it
 *   is, and copies nothing if the room is too small. Ask with NULL and 0 for the length alone.
 * - Text is UTF-8 without a zero at its end.
 * - A terminal is used by one thread at a time.
 */
#ifndef BEONUX_TERMINAL_H
#define BEONUX_TERMINAL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct BeonuxTerminal BeonuxTerminal;

/* Each colour is red, green and blue. */
typedef struct {
  uint8_t text[3];
  uint8_t ground[3];
  uint8_t cursor[3];
  uint8_t numbered[16][3];
} BeonuxTheme;

/* A line keeps its number until it leaves the history. */
typedef struct {
  uint64_t first; /* the oldest one that is kept */
  uint64_t top;   /* the first one of the screen */
  uint64_t end;   /* the one after the last */
} BeonuxLines;

typedef struct {
  uint64_t line;
  uint32_t column; /* from 0 */
  uint8_t shape;   /* 0 a block, 1 a line below, 2 a bar */
  bool is_shown;
  bool blinks;
} BeonuxCursor;

/* Letters next to each other that look the same. */
typedef struct {
  uint32_t bytes;
  uint32_t columns;
  uint16_t link;      /* or 0 */
  uint8_t attributes; /* a sum of BEONUX_BOLD and so on */
  uint8_t underline;  /* 0 none, 1 one line, 2 two, 3 a wave, 4 dots, 5 dashes */
  uint8_t text[3];    /* can be read on its ground */
  uint8_t ground[3];
  uint8_t line[3]; /* of the underline */
  bool has_ground; /* another one than that of the page */
} BeonuxRun;

/* The colours of a run already show BEONUX_FAINT and BEONUX_INVERSE. */
enum {
  BEONUX_BOLD = 1,
  BEONUX_FAINT = 2,
  BEONUX_ITALIC = 4,
  BEONUX_BLINK = 8,
  BEONUX_INVERSE = 16,
  BEONUX_HIDDEN = 32,
  BEONUX_STRUCK = 64
};

/* What beonux_terminal_take_events says. */
enum { BEONUX_BELL = 1, BEONUX_TITLE = 2, BEONUX_BLOCK = 4 };

/* Keys that are held. */
enum { BEONUX_SHIFT = 1, BEONUX_OPTION = 2, BEONUX_CONTROL = 4, BEONUX_COMMAND = 8 };

/* A key is a character of Unicode, or one of these. F2 to F12 come after F1. */
enum {
  BEONUX_KEY_ENTER = 0x110000,
  BEONUX_KEY_TAB,
  BEONUX_KEY_BACKSPACE,
  BEONUX_KEY_ESCAPE,
  BEONUX_KEY_UP,
  BEONUX_KEY_DOWN,
  BEONUX_KEY_RIGHT,
  BEONUX_KEY_LEFT,
  BEONUX_KEY_HOME,
  BEONUX_KEY_END,
  BEONUX_KEY_INSERT,
  BEONUX_KEY_DELETE,
  BEONUX_KEY_PAGE_UP,
  BEONUX_KEY_PAGE_DOWN,
  BEONUX_KEY_F1
};

/* A structured command block marked by the shell (OSC 133). */
typedef struct {
  uint32_t number;
  uint8_t stage; /* 0 asking, 1 running, 2 ended */
  bool has_exit;
  int32_t exit;
  uint64_t duration_ms;
} BeonuxBlock;

/* There is no such line. */
#define BEONUX_NO_LINE SIZE_MAX

BeonuxTerminal *beonux_terminal_new(uint16_t rows, uint16_t columns, uint32_t kept_lines,
                                    const BeonuxTheme *theme);
void beonux_terminal_free(BeonuxTerminal *terminal);
void beonux_terminal_write(BeonuxTerminal *terminal, const uint8_t *bytes, size_t length);
void beonux_terminal_resize(BeonuxTerminal *terminal, uint16_t rows, uint16_t columns);
void beonux_terminal_set_theme(BeonuxTerminal *terminal, const BeonuxTheme *theme);
size_t beonux_terminal_take_answers(BeonuxTerminal *terminal, uint8_t *to, size_t room);
uint32_t beonux_terminal_take_events(BeonuxTerminal *terminal);
size_t beonux_terminal_title(const BeonuxTerminal *terminal, uint8_t *to, size_t room);
BeonuxLines beonux_terminal_lines(const BeonuxTerminal *terminal);
BeonuxCursor beonux_terminal_cursor(const BeonuxTerminal *terminal);
size_t beonux_terminal_text(const BeonuxTerminal *terminal, uint64_t line, uint8_t *to,
                            size_t room);
size_t beonux_terminal_runs(const BeonuxTerminal *terminal, uint64_t line, BeonuxRun *to,
                            size_t room);
size_t beonux_terminal_link(const BeonuxTerminal *terminal, uint16_t link, uint8_t *to,
                            size_t room);
size_t beonux_terminal_key(const BeonuxTerminal *terminal, uint32_t key, uint8_t held, uint8_t *to,
                           size_t room);
size_t beonux_terminal_paste(const BeonuxTerminal *terminal, const uint8_t *text, size_t length,
                             uint8_t *to, size_t room);
size_t beonux_terminal_block_count(const BeonuxTerminal *terminal);
BeonuxBlock beonux_terminal_block_at(const BeonuxTerminal *terminal, size_t index);
size_t beonux_terminal_block_command(const BeonuxTerminal *terminal, size_t index, uint8_t *to,
                                     size_t room);
size_t beonux_terminal_block_folder(const BeonuxTerminal *terminal, size_t index, uint8_t *to,
                                    size_t room);

#ifdef __cplusplus
}
#endif

#endif
