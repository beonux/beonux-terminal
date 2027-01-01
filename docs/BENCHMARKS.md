<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# beonux-terminal · benchmarks

Measured from 30 December 2026 to 1 January 2027 on a Ryzen AI 9 HX 370 with Radeon 890M, GTK 4.24.2, on a hidden screen of 1280 by 800 points, while other work ran on the computer. Times move by a third from run to run, memory by 1 MB.

## Many busy windows

`make work` opens windows of one process and fails above the limits. An agent writes 9,000 lines, then draws a box anew 12 times a second. A build writes three lines 60 times a second.

| Case | Work, of one core | Limit | Own memory | Limit |
| :--- | ---: | ---: | ---: | ---: |
| One agent | 1.3 to 3.0 % | 5 % | 15.3 MB | 20 MB |
| Eight agents | 2.2 to 3.2 % | 5 % | 21.4 MB | 25 MB |
| Eight agents side by side in one tab | 1.8 to 3.2 % | 5 % | 17.9 MB | 20 MB |
| 64 agents, each in a tab of one window | 2.2 to 4.2 % | 5 % | 45.1 MB | 50 MB |
| One build | 2.8 to 3.0 % | 5 % | 14.1 MB | 20 MB |
| Eight builds | 2.8 to 3.3 % | 5 % | 19.5 MB | 25 MB |
| Eight that write without an end, side by side in one tab | shown only | none | 19.0 MB | 20 MB |

These are four runs of 1 January 2027 with the packed history, three of them beside other long trials: the least and the most work, and the most memory. The 64 agents came later the same day, in six looks at a busy computer. They took 9.3 to 15.3 % before hidden tabs were heard in one common round.

The work changes with the clock of the processor. On the same computer, busy with other things, the eight builds took 3.5 to 4.1 percent in four trials.

Own memory is what no other program shares (`Private_Dirty`). An empty GTK window on the same graphics chip has 13.8 MB. One window at rest, with one tab and a program that only waits, has 13.6 MB, in three trials on 1 January 2027. It took 0.0 % of a core in three trials the day before, each looked at for five seconds after 5 and after 10 seconds.

These cases last some seconds. They say nothing about a long time.

## The first window of all

With empty caches, as for a new person, one window at rest has 53 MB until it is closed, and 13 MB at every later start: three trials on 1 January 2027 on the computer above. GTK and the driver build the programs for the graphics chip then, and keep what they needed for it. In a virtual machine it was 84 and 26 MB.

After `beonux-terminal --prepare-graphics` the first window has 13 MB too, in three trials with empty caches. That run took 1.2 to 2.0 seconds the first time, with 200 MB for as long as it ran, and 0.1 seconds when everything was there already. Before the window had its new ground and signs, it took 0.3 to 0.6 seconds and 133 MB.

## A long time

Eight shells in one window wrote coloured lines, Chinese characters and lists of files without a pause, about 2.7 MB of text a second together. Each keeps 10,000 lines. The first column is from a version before the release, and the second from the night to 1 January 2027. The others are from that day: with a packed history, and then also with one store of memory for all threads, as the desktop starts the program.

| After | Before | Level | Packed | One store, 0.0.1 |
| :--- | ---: | ---: | ---: | ---: |
| 5 seconds | 29.2 MB | 25.8 MB | 19.0 MB | 17.7 MB |
| 80 seconds | 32.5 MB | 26.1 MB | 19.1 MB | 17.7 MB |
| 5 minutes | 34.3 MB | 26.2 MB | 19.2 MB | 17.8 MB |
| 11 minutes | 35.0 MB | 26.3 MB | 19.2 MB | 17.8 MB |
| 20 minutes | not tried | 26.3 MB | 19.2 MB | 17.8 MB |

A second run of the packed history, with nearly the same version, ended at 19.3 MB. That is also what it takes when the desktop did not start it.

The limit is 20 MB. `make work` holds a short form of this case to it, as the memory is level after some seconds.

That text packs well. Eight shells wrote real text again and again for half a minute to a minute. The last column is the most of three, or of one where it has a star:

| Text | Before | Packed | One store, 0.0.1 |
| :--- | ---: | ---: | ---: |
| The history of this project, in colours | 23.8 MB | 20.2 MB | 17.9 MB |
| Its source code | 22.8 MB | 19.1 MB | 17.2 MB |
| The journal of the system | 22.3 MB | 17.4 MB | 15.9 MB * |
| A list of 20,000 files, in colours | 21.9 MB | 17.3 MB | 15.9 MB * |

Text that never repeats cannot be packed, and then eight full histories can take more than 20 MB. Packing costs work: real text takes 30 to 55 % more cycles of the processor in the engine, and the text of the long run none that could be seen.

Reading old lines costs more too. In the engine alone, with 10,000 lines of four kinds of text, the best of several rounds each:

| What | Before | 0.0.1 |
| :--- | ---: | ---: |
| Search all lines for a word that is not there | 2.5 to 5.3 ms | 3.5 to 6.9 ms |
| Scroll to the first line, three lines at a time | 8.2 to 8.9 ms | 16.9 to 32.6 ms |
| One step of that, on average | 0.002 to 0.003 ms | 0.005 to 0.009 ms |
| To half the width and back | 4.2 to 11.7 ms | 8.2 to 17.6 ms |

A picture has 16.7 ms on a usual screen, so nobody sees the difference in a step.

One shell at rest has 13.3 MB, and had 13.6 before. Nearly all of it is for GTK and the driver of the graphics chip. Chinese letters and their bold form take 2 MB once, for the fonts.

In a virtual machine, with eight tabs, a version before the release went from 32.7 to 48.2 MB in 19 minutes. The pages that hold the lines differed in size, and each new one left a hole in the memory that nothing fitted into.

The work was 5.6 to 7.4 % of one core with both versions of that night, above the 5 % that the short cases keep to. About two thirds of it was for reading so much text, and the rest for drawing. Since then shells that nobody uses draw together. Each pair ran at the same time, for 45 seconds:

| Eight shells in one window that write without a pause | Before | 0.0.1 |
| :--- | ---: | ---: |
| Nobody uses the window | 6.0 to 6.6 % | 4.0 to 4.4 % |
| A person watches one of them | 5.8 to 7.2 % | 5.4 to 6.6 % |

The second row stays above 5 %: reading alone takes over 4, and the shell before a person draws as often as always.

The last 20 minutes took 3.2 to 6.8 % of one core in thirteen looks of five seconds, 4.4 % in the middle, while many other tests ran on the same computer.

## A small computer, as far as one can try without one

The same cases, one after the other, with the process held to 15 percent of one core (`CPUQuota`):

| Case | Work, of one core | Own memory |
| :--- | ---: | ---: |
| One build | 3.0 % | 14.6 MB |
| Eight agents | 2.5 % | 21.1 MB |
| Eight that write without an end | 5.3 % | 19.1 MB |

GTK draws with Vulkan here. Made to use OpenGL, one agent took 31.6 MB and eight 54.8 MB, with the same work. Which of the two a Raspberry Pi takes was not tried.

## Beside other terminals

The same agent, before the drawing had a budget. Each terminal had its own default settings and opened all windows in one process. In tmux, one window showed eight agents.

| Terminal | One window | Eight windows | tmux with eight |
| :--- | ---: | ---: | ---: |
| beonux-terminal | 16.7 MB, 1.7 % | 35.9 MB, 9.3 % | 14.9 MB, 0.7 % |
| Alacritty 0.17.0 | 44.8 MB, 1.0 % | 234.4 MB, 2.7 % | 26.1 MB, 0.3 % |
| Kitty 0.51.1 | 53.1 MB, 1.0 % | 145.5 MB, 2.0 % | 44.8 MB, 0.3 % |
| Ghostty 1.4.0 | 60.9 MB, 3.3 % | 75.3 MB, 2.0 % | 59.1 MB, 3.7 % |

Our memory was the lowest in each case, but not our work: Alacritty and Kitty used less of the processor. The budget brought eight windows from 9.3 to 2.7 percent. Their settings for history differ from ours: Kitty keeps 2,000 lines, Alacritty 10,000, and Ghostty counts bytes.

## From a key to its answer

A program that answers each key after 1 millisecond, 58 to 68 keys in a run, on 31 December 2026. The time goes from its answer to the picture that the window hands to the desktop. The way from there to the glass of a screen is not in it.

| Terminal | Middle | 95 of 100 within | Runs |
| :--- | ---: | ---: | ---: |
| beonux-terminal, before | 49.8 ms | 50.5 ms | 3 |
| beonux-terminal | 0.9 ms | 1.3 ms | 5 |
| Alacritty 0.17.0 | 0.7 ms | 0.8 ms | 2 |
| Kitty 0.51.1 | 0.7 ms | 1.0 ms | 2 |
| Ghostty 1.4.0 | 16.0 ms | 24.7 ms | 2 |

The window now gives a program up to 3 milliseconds after a key, so the answer is in the picture of the key itself. A program that needs longer waits for the next picture of the screen. With the list of sessions it is the same: 0.9 to 1.0 ms in three runs on 1 January 2027, and 0.8 to 1.0 without it.

## Start

From the call until a program in the window has run, the middle of ten starts in turn, on 31 December 2026, with a load of about 10 on 24 threads from other work:

| Terminal | Until the program runs |
| --- | --- |
| WezTerm | 50 ms |
| beonux-terminal | 80 ms |
| Alacritty 0.17.0 | 101 ms |
| Kitty 0.51.1 | 217 ms |
| Ghostty 1.4.0 | 245 ms |

The program starts while the window still opens. Before that change it ran after 88 milliseconds, and after 68 with it, in a trial of both in turn. This says nothing about when a window can be seen. The list of sessions came later: in three trials of both in turn on 1 January 2027, the start took 64 to 72 milliseconds without it and 68 to 73 with it.

## Large outputs

Each window reads four files with `cat` and then says where its cursor is, so nothing is left unread. Megabytes in a second, the middle of five runs in turn, on 31 December 2026:

| Terminal | Plain | Many colours | Many languages | Lines of one letter |
| :--- | ---: | ---: | ---: | ---: |
| beonux-terminal, before | 207 | 67 | 113 | 18 |
| beonux-terminal | 318 | 137 | 166 | 20 |
| Alacritty 0.17.0 | 95 | 111 | 113 | 13 |
| Kitty 0.51.1 | 214 | 141 | 163 | 18 |
| Ghostty 1.4.0 | 347 | 66 | 244 | 30 |

Ghostty was ahead of ours in three of the four, and Kitty about level in all but plain text. With much other work on the computer, all of them fell to half and less. So take none of these as an order of rank.

## The engine alone

`make bench` reads 8 MB of each kind and takes the best run.

| Text | Speed |
| :--- | ---: |
| Plain | 444 to 445 MB/s |
| Many colours | 164 MB/s |
| Many languages | 206 to 208 MB/s |
| Lines of one letter | 53 to 54 MB/s |
| A full screen, drawn anew | 1,031 to 1,039 MB/s |

## Not measured

A real Raspberry Pi, the time from a key to the light of a real screen, and the use of the battery.
