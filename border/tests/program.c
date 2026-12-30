/* SPDX-License-Identifier: MIT OR Apache-2.0 */
/* A program in C that uses the engine as the Mac app will. `make border` builds and runs it. */
#include "beonux_terminal.h"

#include <assert.h>
#include <stdio.h>
#include <string.h>

/* As in Rust, where border/tests/calls.rs looks at the same numbers. */
_Static_assert(sizeof(BeonuxTheme) == 57, "theme");
_Static_assert(sizeof(BeonuxLines) == 24, "lines");
_Static_assert(sizeof(BeonuxCursor) == 16, "cursor");
_Static_assert(sizeof(BeonuxRun) == 24, "run");
_Static_assert(offsetof(BeonuxCursor, shape) == 12, "shape");
_Static_assert(offsetof(BeonuxRun, link) == 8, "link");
_Static_assert(offsetof(BeonuxRun, text) == 12, "text");
_Static_assert(offsetof(BeonuxRun, has_ground) == 21, "ground");
_Static_assert(BEONUX_KEY_F1 == 0x11000E, "keys");

static void write_text(BeonuxTerminal *terminal, const char *text) {
  beonux_terminal_write(terminal, (const uint8_t *)text, strlen(text));
}

int main(void) {
  BeonuxTheme theme = {.text = {241, 240, 248}, .ground = {13, 13, 24}, .cursor = {172, 178, 255}};
  BeonuxTerminal *terminal = beonux_terminal_new(5, 20, 100, &theme);
  assert(terminal != NULL);
  write_text(terminal, "\033]2;kitchen\007\033[1mbread\033[m is \033[7mbaked\033[m\033[6n");

  uint8_t bytes[64];
  assert(beonux_terminal_text(terminal, 0, bytes, sizeof bytes) == 14);
  assert(memcmp(bytes, "bread is baked", 14) == 0);
  /* Without room there is only the length, and nothing is lost. */
  assert(beonux_terminal_take_answers(terminal, bytes, 2) == 7);
  assert(beonux_terminal_take_answers(terminal, bytes, sizeof bytes) == 7);
  assert(memcmp(bytes, "\033[1;15R", 7) == 0);
  assert(beonux_terminal_take_answers(terminal, bytes, sizeof bytes) == 0);
  assert(beonux_terminal_title(terminal, bytes, sizeof bytes) == 7);
  assert(beonux_terminal_take_events(terminal) == BEONUX_TITLE);

  BeonuxRun runs[8];
  assert(beonux_terminal_runs(terminal, 0, runs, 8) == 3);
  assert(runs[0].bytes == 5 && runs[0].attributes == BEONUX_BOLD && !runs[0].has_ground);
  assert(runs[2].has_ground && memcmp(runs[2].ground, theme.text, 3) == 0);
  assert(beonux_terminal_text(terminal, 99, bytes, sizeof bytes) == BEONUX_NO_LINE);

  assert(beonux_terminal_key(terminal, BEONUX_KEY_UP, 0, bytes, sizeof bytes) == 3);
  assert(memcmp(bytes, "\033[A", 3) == 0);
  assert(beonux_terminal_cursor(terminal).column == 14);
  assert(beonux_terminal_lines(terminal).end == 5);
  beonux_terminal_free(terminal);
  puts("The program in C works.");
  return 0;
}
