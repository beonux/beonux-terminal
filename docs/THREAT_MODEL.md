<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Threat Model (`beonux-terminal`)

A terminal shows what any program writes: a file from a stranger, the answer of a server, the log of a website. What could go wrong for a person: such a text runs a command, learns a secret, or stops the work of all windows.

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    EXT["<b>Not trusted</b><br/>Output, pasted text"]:::ingress
    READ["<b>Engine</b><br/>Strict reading, limits"]:::security
    WINDOW["<b>Window</b><br/>Runs as the person"]:::control
    OUT["<b>Desktop</b><br/>Clipboard, notices, links"]:::storage
    EXT --> READ
    READ --> WINDOW
    WINDOW --> OUT
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. Where trust begins - what a program writes goes through the engine,
which has no window, no file and no network, and only a few orders go on from
there to the desktop.

**Legend:** blue is what is not trusted, green is a check, amber is what does
the work, grey is what the desktop gets. A solid line is the way of the data.

**Terms & units:** Escape sequence: an order to the terminal among the text.

| What could happen | What stands against it | Where that is tested |
| :--- | :--- | :--- |
| A text makes the terminal type something into the shell | No answer repeats the title or the clipboard | `a_title_and_the_clipboard_are_never_told_to_a_program` and `questions_get_their_answers` in `tests/terminal.rs` |
| A program reads the clipboard, which may hold a password | It gets no answer | the same |
| A text makes the terminal read a file | An order for a picture with the name of a file is refused | `no_program_makes_the_terminal_read_a_file` in `tests/pictures.rs` |
| A pasted text runs at once | Signs that control are taken out, and it cannot leave the frame that says "pasted" | `pasted_text_cannot_press_enter_or_leave_its_frame` in `tests/input.rs`, a proof in `proofs/`, the fuzz target `paste` |
| A link leads into the system, such as to a file | Only a person opens one, with Ctrl and a click, and only `http` and `https` | `only_links_to_the_web_are_opened` in `app/src/view/hand.rs` |
| The name of a tab or a notice reads as another one | Only signs that can be seen plainly stay in it | `titles_are_clean_and_can_be_put_back` in `tests/terminal.rs`, `tests/notices.rs` |
| Broken or hostile output ends the terminal | What makes no sense is left out | `tests/corpus.rs`, the fuzz targets `stream` and `window` |
| Output fills the memory | Each thing that a program can make grow has a limit: the history, one order, answers, blocks, pictures, links | `the_history_keeps_its_limit_and_its_numbers` in `tests/screen.rs`, `a_command_over_the_limit_is_dropped_whole` in `tests/reader.rs`, `answers_that_nobody_reads_have_a_limit` in `tests/terminal.rs`, `the_blocks_of_a_long_session_have_a_limit` in `tests/blocks.rs`, `the_memory_for_pictures_has_a_limit` in `tests/sixel.rs` |
| A program asks and never reads the answers | They wait with a limit, and the window goes on | `app/tests/asking.rs` |
| A program writes without end to slow the computer | The budget holds the work of the drawing. A large output may take more while it lasts | `app/tests/budget.rs`, `scripts/measure_work.py`, a proof in `proofs/` |
| A notice brings a link or a picture, or comes without end | Its text is plain and has a limit, and there is at most one each second | `no_program_puts_html_into_a_notice` in `app/src/notices.rs`, `tests/notices.rs` |
| A notice shows a password from a command | It has only the first word of the command | `a_notice_shows_no_words_that_may_be_secret` in `app/src/view/news.rs` |
| One window too many takes all shells with it | It is refused, and the others go on | `app/tests/room.rs` |
| Another account reads which folders were open | The file is for its person only | `nobody_else_can_read_the_file` in `app/tests/keeper.rs` |
| A changed file makes the terminal open windows without end | It has limits, and one wrong line brings nothing back | `tests/places.rs`, the fuzz target `places` |
| Memory is misused | `unsafe` is forbidden in the engine, the session and the window. Only `border/` has it, and the window does not use that | The compiler |

## What this does not cover

- **A program that you start** has all your rights. The terminal is no sandbox.
- **Text can lie.** A program can write something that looks like a prompt, a password question or a result, and it can mark commands that never ran.
- **A link can say one thing and lead to another.** The terminal does not show the address before it opens it.
- **The clipboard can be changed** by a program, without a question. Look at what you paste.
- **Pasted lines run one by one** in a shell that does not know the frame, such as dash. bash, zsh and fish know it.
- **The kept text** is off. With `keep-text = yes` the last lines of each shell lie in a file, readable by you and by every program that runs as you.
- GTK, the driver of the graphics chip and the desktop are trusted. GTK reads the PNG pictures.

Report a weakness [privately](../SECURITY.md).
