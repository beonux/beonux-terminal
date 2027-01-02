<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Beonux Terminal: user manual

A terminal is a window in which you give commands by writing them. Beonux Terminal opens with your usual shell, and reads the files of your shell as always.

## Each command is a block

A command, what it wrote, its result and its time belong together. A command that failed has a red line at its left.

It says so with its code: "Failed after 0.02 s (code 3)". One that you ended yourself with Ctrl C says "Stopped".

- **Choose a block** with Ctrl Shift ↑ and ↓. Esc lets go of it.
- **Its menu** opens with Ctrl Shift Enter: copy the output, copy the command, or run it again.
- **Mark a part** with the mouse. With a finger, rest on a word and move on.

Blocks work in bash, zsh, fish and Nushell. Other shells work too, only without blocks. A shell that you start by hand inside another one is a single block. It has all that you do in it.

## Keys

On Beonux, Super does the same as Ctrl and Shift together. This holds for T, N, W, F, C, V, + and −.

| Keys | What they do |
| :--- | :--- |
| Ctrl Shift B | Show or hide the list of sessions |
| Ctrl Shift F1 | Open this guide |
| Ctrl Shift F2 | Rename the session |
| Ctrl Shift Page Up, Page Down | Move the session up or down in the list |
| Ctrl Shift T, N, W | New tab, new window, close the tab |
| Ctrl Shift Q | Quit Terminal |
| Ctrl Tab, Ctrl Shift Tab | Next tab, the one before |
| Ctrl Shift O, E | Another shell beside this one, or below it |
| Ctrl Alt and an arrow | Go to the shell that way |
| Ctrl Alt Shift and an arrow | Move the border that way |
| Ctrl Shift M | This shell alone, and all of them again |
| Ctrl Shift F | Find |
| Ctrl Shift C, V | Copy, paste |
| Ctrl Shift R | Run the block again |
| Ctrl +, Ctrl −, Ctrl 0 | Larger, smaller, usual letters |
| Shift Page Up, Page Down, End | Back, forward, to the end |
| Ctrl and a click | Open a link |

## The list of sessions

Each tab is a session. With the second one, a list of all sessions appears at the left. They stand under the name of their project. The name is that of the folder with `.git` in it, or else that of the folder itself.

A session that needs you moves to the top of the list. It goes back to its project when its program goes on. Ctrl Tab follows the order of the list.

A sign at the right of a line says what the program does:

| Sign | Meaning |
| --- | --- |
| A ring with a point | Needs you |
| A ring that is partly full | Working |
| A disc with a tick | Done, and you have not seen it |
| A triangle | Failed |
| A point | Something new |

A program without a sign has said nothing about itself. The terminal does not guess.

To give a session a name, press its line twice, or Ctrl Shift F2. Return keeps the name and Escape forgets it. To go back to the name that the program gives, leave the field empty.

Drag a line to another place to change the order. With a finger, rest on the line first. Over another project, the whole project moves.

In a narrow window the list lies over the shells. The button beside the menu opens it, and Escape closes it. In a wide window, the same button and keys hide the list or bring it back.

## Several shells in one tab

Choose **Shell beside** or **Shell below** in the menu, or press the keys above. The new shell starts in the same folder. The one with the frame gets what you type; a click goes to another.

Pull the line between two to give one of them more room. If there is no room for another one, you hear the bell.

Ctrl Shift W closes the shell in use, and the tab with the last one. The cross beside a session in the list closes all of its shells.

## After a restart

If the computer restarts or the terminal stops, the next start brings your windows back. You get the tabs, the shells side by side, and their folders. What ran in them does not start again. If you closed the windows yourself, the next start is empty.

The text does not come back, because it may hold a password. Nothing of it is written to the disk.

If you want it back, set `keep-text = yes`. Then the last 1,000 lines of each shell lie in `~/.local/state/beonux-terminal`, where only you can read them. They go when you close the last window.

## Pictures

Programs can show pictures between the text, such as `kitten icat photo.png` or `magick photo.png sixel:-`. A picture scrolls with its lines and grows with the letters. In tmux, Sixel works at once. `kitten icat` needs `set -g allow-passthrough on` in the settings of tmux.

The terminal never opens a file because a program names it, so programs send the picture itself. All pictures of a shell together have 64 MB, and the oldest go first. Pictures that move are not shown.

## Notices and progress

A program can tell you something while you look elsewhere, such as an AI agent that waits for you. You see it as a notice of the desktop, and its line in the list gets a sign. A click on the notice goes to the tab. If you look at the tab already, nothing happens.

A command that ran for 10 seconds or more also tells you its end, if you look elsewhere. The notice names only the program, because the other words of the command may hold a password.

A program that says how far it has come has a ring in the list that fills.

To try it, write this and go to another tab:

```sh
sleep 12
sleep 3; printf '\033]9;Hello\007'
printf '\033]9;4;1;38\007'; sleep 5; printf '\033]9;4;0\007'
```

## Closing

If a command still runs, the window asks once. Enter and Esc keep the command. Only the button **Close** ends it.

## Settings

Write them into `~/.config/beonux-terminal/settings`. A change counts at once, and what you leave out stays as it is:

```ini
letters = 13             # pixels at the usual text size, from 8 to 55
font = Beonux Sans Mono  # one in which all letters are equally wide
lines = 10000            # rows above the screen, for new tabs, 100000 at most
theme = system           # or light, or dark
notices = yes            # or no: none on the desktop
keep-text = no           # or yes: the text comes back after a restart
```

The program never writes this file. A size that you chose with a key holds for that window only. If you choose larger text for the whole desktop, these letters grow too.

## Many windows at once

All windows share one limit for their work. The window that you use comes first. The others show what is new a little later, after about a second at most. Nothing is lost.

## With a screen reader

A screen reader such as Orca gets the text that a shell shows, and the place of the cursor. It hears what is new, and each shell and each session has its name. We have tried this with the interface that screen readers use, and not yet with Orca itself.

## When something does not work

| What you see | What it means |
| :--- | :--- |
| This program cannot start | The program behind `-e`, or your shell, is not there or may not run. **Open a shell** gives you one in its place |
| Too many files are open | The system gives the terminal no more files. Close a tab or a window, and try again. What is open goes on |
| A command makes no block | Its shell does not mark commands: see above |
| A very long output is no block | Its first lines have left the history, and a part is never copied as the whole. Set `lines` higher |
| A setting changes nothing | The line makes no sense to the program. The journal names it: `journalctl --user -b \| grep beonux-terminal` |
| No picture | The program asks for a kind of picture that this terminal does not know, such as one that moves |

Beonux Terminal uses no network. A program can put text on the clipboard, but it cannot read it.

`beonux-terminal --help` has the options of the command line. On another desktop than Beonux, let `beonux-terminal --prepare-graphics` run once after the sign-in. It gets the graphics chip ready and ends, and the very first window needs 13 MB and not 53.
