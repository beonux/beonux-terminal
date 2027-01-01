<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# beonux-terminal · benchmarks

Measured on 30 and 31 December 2026 on a Ryzen AI 9 HX 370 with Radeon 890M, GTK 4.24.2, on a hidden screen of 1280 by 800 points, while other work ran on the computer. Times move by a third from run to run, memory by 1 MB.

## Many busy windows

`make work` opens windows of one process and fails above the limits. An agent writes 9,000 lines, then draws a box anew 12 times a second. A build writes three lines 60 times a second.

| Case | Work, of one core | Limit | Own memory | Limit |
| :--- | ---: | ---: | ---: | ---: |
| One agent | 1.3 % | 5 % | 15.3 MB | 20 MB |
| Eight agents | 2.8 % | 5 % | 28.1 MB | 40 MB |
| Eight agents side by side in one tab | 3.7 % | 5 % | 27.5 MB | 40 MB |
| One build | 3.0 % | 5 % | 13.9 MB | 20 MB |
| Eight builds | 3.8 % | 5 % | 19.1 MB | 40 MB |

The work changes with the clock of the processor. On the same computer, busy with other things, the eight builds took 3.5 to 4.1 percent in four trials.

Own memory is what no other program shares (`Private_Dirty`). An empty GTK window on the same graphics chip has 13.8 MB. One window at rest, with one tab and a program that only waits, has 13.4 MB and takes 0.0 % of a core: three trials on 31 December 2026, each looked at for five seconds after 5 and after 10 seconds.

These cases last some seconds. They say nothing about a long time.

## A long time

Eight tabs wrote coloured lines, Chinese characters and lists of files without a pause, in a virtual machine with Beonux, on 31 December 2026:

| After | Own memory |
| :--- | ---: |
| The start of all | 32.7 MB |
| 1.5 minutes | 41.5 MB |
| 4 minutes | 44.3 MB |
| 9 minutes | 46.6 MB |
| 19 minutes | 48.2 MB |

On the computer above, the same kind of output took 5.6 to 6.4 % of one core over eleven minutes, with two such trials at once. The short cases stay below 5 %.

The memory is above the limit of 40 MB that the short cases have. The number of lines stays the same; the pages that hold them differ in size, and leave holes in the memory that nothing fits into. It rises less and less.

Since then the room of the oldest page is used again. Both versions ran at the same time on the computer above, with eight tabs in one window and the same kind of output, in the night to 1 January 2027:

| After | 0.0.1 | With the repair |
| :--- | ---: | ---: |
| 5 seconds | 29.2 MB | 25.8 MB |
| 80 seconds | 32.5 MB | 26.1 MB |
| 5 minutes | 34.3 MB | 26.2 MB |
| 11 minutes | 35.0 MB | 26.3 MB |

The repair takes as much work as before: 5.6 to 7.4 % of one core.

## A small computer, as far as one can try without one

The same cases, one after the other, with the process held to 15 percent of one core (`CPUQuota`):

| Case | Work, of one core | Own memory |
| :--- | ---: | ---: |
| One build | 3.3 % | 13.9 MB |
| Eight agents | 3.2 % | 29.6 MB |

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

The window now gives a program up to 3 milliseconds after a key, so the answer is in the picture of the key itself. A program that needs longer waits for the next picture of the screen.

## Start

From the call until a program in the window has run, the middle of ten starts in turn, on 31 December 2026, with a load of about 10 on 24 threads from other work:

| Terminal | Until the program runs |
| --- | --- |
| WezTerm | 50 ms |
| beonux-terminal | 80 ms |
| Alacritty 0.17.0 | 101 ms |
| Kitty 0.51.1 | 217 ms |
| Ghostty 1.4.0 | 245 ms |

The program starts while the window still opens. Before that change it ran after 88 milliseconds, and after 68 with it, in a trial of both in turn. This says nothing about when a window can be seen.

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
