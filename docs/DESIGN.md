<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Design of beonux-terminal

Beonux Terminal is the place for commands in Beonux. It is made for many windows and tabs with programs that never rest, such as AI agents in tmux, and for small computers.

This page says what is built, and at its end what is not.

## What must hold

1. A program that writes without end never stops the window from answering.
2. All windows together take at most 5 percent of one processor core. Large outputs are the exception: they may take more, as long as they last.
3. What a program writes can never run a command, read a file or read the clipboard.
4. Nothing that a person typed or saw is lost when the window changes its size.
5. Text has a contrast of at least 7 to 1 on the page, in light and in dark.
6. Everything works by mouse, by touch and by keyboard. Each control is at least 44 by 44 pixels. A finger that moves scrolls, one that taps old output chooses its block, and one that rests on a word marks it and takes more while it moves on. Only a tap at the prompt, or in a program that fills the window, asks for the keyboard on the screen: one on old text or on the empty part above does not.
7. The app sends nothing to the internet.
8. A screen reader gets the name of everything that can be used, the text that a shell shows, and the place of the cursor. It hears what is new, and no line again that only moved up. Until it asks for the first time, this takes no work.

## How it is built

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    SHELL["<b>Shell or program</b><br/>bash, zsh, fish, tmux"]:::control
    SESSION["<b>Session</b><br/>starts it, reads and writes"]:::ingress
    ENGINE["<b>Engine</b><br/>screen, history, blocks"]:::storage
    BUDGET["<b>Budget</b><br/>says when a picture is due"]:::security
    WINDOW["<b>Window</b><br/>GTK 4, list, menu, search"]:::ingress
    CHIP["<b>Graphics chip</b>"]:::control
    SHELL -->|"text and orders"| SESSION
    SESSION -->|"what was typed"| SHELL
    SESSION --> ENGINE
    ENGINE -->|"changed lines"| WINDOW
    BUDGET --> WINDOW
    WINDOW --> CHIP
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. How text reaches the screen - a thread for each tab reads what the
program writes and gives it to the engine, and the window draws the lines that
changed when the budget allows it.

**Legend:** blue is ours and talks to a person or a program, grey keeps the
text, green sets the limit, amber belongs to the system. A solid line shows who
hands what to whom.

**Terms & units:** GTK 4: the parts that draw a window. tmux: a program that
keeps several terminals in one.

### The engine

The engine has no window, no thread and no other crate. It gets bytes and keeps three things: the screen, the lines above it, and the commands. Bytes in any order are allowed: what makes no sense is left out, and nothing makes it stop. Every number from a program has a limit.

Lines that leave the screen go into an open page of 256. When it is full, it is packed: numbers of one kind stand together, and what came before is not written again. A line took 75 to 180 bytes before and takes 15 to 32 now. The packer is our own, in safe code, and writes the block format of LZ4.

The packed pages stand one after the other in a ring of bytes. When 10,000 lines are full, the oldest page leaves it at the front and the new one goes in at the end. So no page leaves a hole, and the memory stays level: [measured over 20 minutes](BENCHMARKS.md#a-long-time). One page at a time is unpacked again, for who scrolls, searches or copies. Where a command begins is kept beside the packed page, so the jump to it unpacks nothing.

Each thread that reads from a program gets a store of memory of its own from the C library, with room that nobody uses. Started from the desktop, the program has one store for all, and gives free room back: the settings stand in `org.beonux.Terminal.desktop`, as the library only hears them before a program begins. Programs in the terminal do not get them. Started in another way, everything works as well, with about 1.5 MB more.

When the window gets narrower or wider, long lines are broken anew, and the cursor stays at its letter. Who reads old lines keeps the same line at the top, and what is marked stays marked, and in sight if it was. A narrow window needs more lines for the same text, so the history holds up to four times as many then, and nothing is lost when the window is wide again. New output brings it back to its usual size, page by page.

Nothing is cut off in a quarter of a screen of 1280 pixels, also when two shells share it. The search gets shorter there, and stands on two lines when that is not enough.

### The list of sessions

A tab is a session: one shell, or several that share its place. One session needs no list, and the window is as calm as a sheet of paper. With the second one the list appears at the left. A person can show or hide it at any time, and the window remembers that until it is closed.

- **Order:** Who needs a person stands at the top. Then come the projects, in the order of their first session. Ctrl Tab goes the same way.
- **Project:** The folder with a `.git` in it or above it, or else the folder itself. The answer is kept until the folder changes. Another thread looks for it, so a disk of a computer that does not answer does not stop the window.
- **Names:** A person can give a session a name. It stays, whatever programs say, and comes back after a restart. An empty name is the way back. No line moves while a name is written.
- **Moving:** A line can be dragged, or moved with the keys. Within its project only the session moves. Over another project its own project moves as a whole, because a session cannot leave its folder.
- **Signs:** A sign says what a program itself has told: its state (OSC 7501), its progress (OSC 9;4) or a notice. Nobody guesses from the text on the screen, so a program that tells nothing has no sign. Each sign has its own shape, a meaning for a screen reader, and stands still.
- **Cards:** Each shell lies on a card. With a list, or with several shells in a session, its first line says the name, the folder and the program that runs. Only the first word of a command is shown, because the others may hold a password.
- **Narrow windows:** Under 610 pixels the list lies over the shells when a person asks for it, and goes when a session is chosen.
- **The upper edge:** Beonux has a control in its middle, 144 wide and 23 high. Nothing of ours takes a press there.
- **Size:** The list comes and goes at once, without a movement. So a program hears of its new size once.

### The menu

The menu behind the b has what opens something: a tab, a window, another shell, the guide, the window on the app. The way out stands at its end. What acts on something is where that thing is: two presses on a name rename it, and the search has its button. F1 and Ctrl Q belong to the programs in the terminal, so the guide and the way out take Shift as well.

### The commands

The shell marks where its question, the command and the output begin, with the marks known as OSC 133. zsh and bash learn them when they start, and the files of the person are read as always. A block is a command with its output, its result and its time. fish and Nushell mark them themselves. A restricted bash (rbash) is served like bash. A shell without marks, such as sh, dash, ksh, mksh, tcsh, csh, ash, Xonsh or Elvish, works too, only without blocks. Each of these and Nushell was tried by hand. A program that is killed cannot put the line back as it was; zsh and bash repair it before the next prompt. A test lives through a day in zsh, bash and fish: it corrects, completes, searches, stops, pastes, resizes, opens a full-screen program and leaves.

Beonux sends Super with A, C, F, S, V, X and Z to a terminal as Control and Shift with that letter. At a prompt C copies, V pastes, F searches, and the others do nothing. An editor gets all seven while it has set the user variable `beonux_editor` (OSC 1337, `SetUserVar`) to a value. An empty value or the next prompt ends that.

### Drawing

GTK draws on the graphics chip. There is one way of drawing, and each line that has not changed is used again. A program can say that its picture is not finished; then the window waits, at most 150 milliseconds.

### The first window

GTK and the driver build programs for the graphics chip when something is drawn for the first time, and store them. The memory for that stays with the process that does it. So `beonux-terminal --prepare-graphics` does it in a process of its own, which draws each kind of thing once into a window that never appears, and ends. If the desktop does not answer, it gives up after 13 seconds. Beonux runs it after each sign-in, so it also follows an update of GTK or the driver. Every program that our window needs has to be among those prepared; a test compares the two lists.

### The budget

The kernel says how much of the processor the terminal has used. After each picture the thread that draws waits until this is one part in 34. The threads that read what programs write count too, but at most as much as the drawing, so a large output does not stop the pictures. A fast computer therefore draws every picture of the screen, and a slow one draws as many as it can afford. For a window that nobody uses all the reading counts. When programs write very much, such windows and shells draw together at one beat, once in 987 milliseconds, so that GTK goes through its work once for all shells of a window. No debt outlasts a large output by more than that. No picture waits longer than this:

| Who looks | Longest wait |
| :--- | ---: |
| A person who has just typed, after the first picture | 34 ms |
| A person who reads | 89 ms |
| Another window is in use, or another shell of the tab | 987 ms |

The first picture after a key never waits, and it is charged like every other. A key alone makes no picture: the answer of the program does. A picture before it would hold up the answer until the next one of the screen.

GTK goes through its drawing once for each key, whether something has changed or not, and then not again before the next picture of the screen. So the window gives the program up to 3 milliseconds after a key. A shell answers within one, and its answer is in the picture of the key itself. The window does no work while it waits.

A tab behind another one is not drawn at all. The window still listens for a title, a bell or a sign from it. All hidden tabs are heard in one common round, a tenth of a second after the first of them has written. The others then find the round planned and wake nobody, so the work of the window does not grow with each tab. A tab that comes to the front before its round is drawn instead. A hidden tab is read like one in a window that is not in use.

All these numbers are from the Fibonacci series, so each step is close to a power of the golden ratio.

A reader wakes up for each piece that a program writes. When the program pauses between them and the window has not drawn the last one yet, the reader collects for 13 milliseconds, or for 55 while another window is in use. For a tab that nobody sees it collects for 233, as long as the program writes less than the kernel holds meanwhile. It stops at once when the tab comes to the front. A program that writes without a pause is read at full speed, unless it writes very small pieces: after four of less than 256 bytes the reader rests for a millisecond, and the kernel holds what comes meanwhile.

What programs tell the window, such as a title, a sign or how far they have come, is shown in one picture of the list, a tenth of a second after the first of it. A program that tells a thousand titles a second therefore costs ten pictures.

### Starting a program

The program starts before the window is there, while the graphics chip gets ready. It gets the size that the window will most likely have. If the desktop gives the window another size, the program hears of it, as with every later change.

A second small program, `beonux-terminal-start`, takes the new terminal as its own and then becomes the shell. So neither the engine, the session nor the window needs unsafe code.

bash and zsh read a small file of ours first. A package puts these files under `/usr/share`. Where none did, as after `cargo install`, the window carries them itself: at its start it puts them into the data folder of the person, `~/.local/share/beonux-terminal/shell`, and replaces them when they differ. If that fails, the shell starts as it always does, without blocks. The window looks for `beonux-terminal-start` in its own folder first, so both programs have to be installed.

### A desktop that does not answer

GTK asks the portal of the desktop for the settings before it opens a window, and waits for as long as that takes. So the program asks first, for one second at most. If the portal is silent, the program starts itself once more without portals and reads the same settings from the desktop directly: the window comes. Programs in the terminal use the portals as always. A second window comes from the process that runs, and asks nobody. When the program that is open ends before it has answered, the next one asks the portal too.

### Many windows

GTK ends the whole process when it can open no more files, and every shell would go with it. So the terminal raises its limit for open files to 4,096 at the start, or as far as the system allows. A program in a window gets the limit back that the terminal was started with. No window and no tab opens without room for it: the terminal says so and goes on. Saying it takes a window too, which needs about forty files for a moment. So 59 stay free for each new program, and the same failure is told only once at a time. It counts the windows for that, because a new one opens some of its files a moment later.

### What a program may ask

| It may | It may not |
| :--- | :--- |
| Set the title, the folder and the colours | Read the title back |
| Put text on the clipboard | Read the clipboard |
| Mark a link | Open one: only a person does, with Ctrl and a click |
| Show a notice, while nobody looks at its tab | Put a link or a picture into one, or show more than one each second |
| Show a picture that it sends itself | Make the terminal open a file |
| Ask for the mouse and for the whole screen | Keep them when the shell asks for the next command |

Pasted text loses the signs that would end the paste early, so it cannot run by itself in a shell that knows this.

### Notices and progress

Notices come as OSC 9, 777 or 99, and progress as OSC 9;4. A notice is for a person who looks elsewhere: the window shows none for the tab in use. Each tab has one place on the desktop, so a new notice replaces its last one. A command of 10 seconds or more tells its end by itself, with its first word only.

The desktop asks for no pictures of a covered window. So a view that waits for a picture longer than a second listens without one. The line for the progress never moves by itself, so it costs no work.

### Several shells in one tab

A tab can be divided, beside or below, as often as there is room: a half has at least 89 pixels, and the two halves are equal at first. Each division is a `gtk::Paned`, so the mouse, a finger and the keyboard move its border, and no border hides a shell behind it. A new shell starts in the folder of the one in use. When one ends, those beside it get its place.

The shell in use has a frame in the accent colour, and the tab has its name. For the budget the others count like another window: they wait longer when the work runs short, and not otherwise. The way from one shell to the next comes from the divisions and not from pixels, so it is known before anything is drawn.

One shell can have the whole tab for a while. The tab then says how many there are. The others go on, and a notice of theirs marks the tab as if another tab were in use.

### Pictures

Programs send pictures in two ways: with the orders of the Kitty terminal, or as Sixel. tmux knows Sixel and hands it on. For the other way it moves characters that stand for parts of a picture, and the terminal draws those parts there.

- A row has a number if a picture begins in it. So the picture goes where its row goes, also into the history, and is gone with it.
- A Sixel picture lies in its cells, as programs expect: what is written there later takes its place. Other pictures lie before the text or behind it until a program takes them away.
- Sizes are kept in cells, so a picture grows with the letters.
- A picture has at most 16 million pixels, a side at most 10,000, and all pictures of a shell 64 MB. A Sixel picture that would paint for longer than a tenth of a second is refused.
- GTK reads PNG files. One with more than 262,144 pixels is read in another thread, so that the window never waits for it.
- Only the pictures that can be seen are kept ready for the graphics chip.

### Windows that come back

A file says which windows, tabs and shells there are, and in which folders. It lies in the folder for the state of programs, `~/.local/state/beonux-terminal`, and only its person can read it. It goes with the last window. So if it is there at the start, the computer or the terminal has stopped, and the windows come back.

- It is written two seconds after a change, whole or not at all, and only if it says something else.
- The old file is gone before its windows open. Should they end the terminal, the next start is empty.
- If one line makes no sense, nothing comes back. Half of a window would be worse than none.
- When the system stops, it may end the shells first. So the file stays as it was for ten seconds after a shell was killed.
- Only shells come back. Nobody knows what another program would do a second time.
- A tab that nobody has looked at has its name and no shell yet. So forty tabs open as fast as one.

What programs wrote may hold a password. So the text stays off the disk, unless the person sets `keep-text = yes`. Then the last 1,000 lines of each shell come back with their colours, without blocks and links. They are written after 34 seconds at the soonest.

### Without a graphics chip

GTK then draws with the processor, by itself. Everything works and looks the same, with more work. All window tests pass so.

### Closing while a command runs

The window asks once before it stops a command. The button that closes looks like one that takes something away, and Return never presses it. Return, Escape and closing the question keep the command. The look and the order of the buttons are those of `docs/CONTROLS.md` in beonux-common.

### The settings

The size of letters in the file, and one that is chosen with a key, holds at the usual text size of the desktop. With larger text there, the letters of every shell grow by the same share, at once.

One file has them, and the app only reads it, so a tool for dotfiles can own it. A line that makes no sense changes nothing else: a mistake never costs a person their terminal. More history for a tab means more memory; 100,000 lines are the limit.

## What is proved

`proofs/` has models of four rules, written by hand, and Lean checks what they say. The theorems hold for the models; the tests hold the program to the same rules.

| Rule | What is proved |
|---|---|
| The history | New output never leaves two pages of 256 lines more than was asked for, nor fewer once so many have come. A new width keeps every line, up to four times as many. A line never changes its number. |
| The budget | Whenever nothing is owed, drawing was charged for less than 5 percent of the time since the start. A picture that took longer than 20 ms is charged for 20 ms. Nobody waits longer than their patience, also when all wait for the common beat. |
| A new width | Cutting a line into another width loses, doubles and moves no character. |
| Pasted text | No escape is left in it, so no text can end the frame that says it was pasted. |

## Small computers

The engine and the session build for 64-bit ARM, as in a Raspberry Pi 4 or 5, and the CI runs their tests on ARM. The budget holds the share of the processor the same on a slow computer; there are only fewer pictures. **It has not been tried on a real Raspberry Pi yet.** On such a chip GTK may take another way to the graphics chip (OpenGL), which took 30 MB in place of 15 MB on the computer where this was measured.

## What is missing

- Shortcuts of one's own. A size of letters chosen with a key is not remembered; the file with settings has the usual one.
- Pictures that move, and those of iTerm2 (OSC 1337).
- The Mac app. The engine and its border to C and Swift (`border/`, with `beonux_terminal.h`) are ready; a first app in Swift is in `macos/`, and the CI builds and tests it. Nobody has used it on a Mac of their own yet, and no release has it.
- When the terminal itself is started by a script in the background, Ctrl+C does nothing in it. Linux hands this on to every program, and there is no safe way to undo it.
