<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# beonux-terminal · benchmarks

Measured on 30 December 2026 on a Ryzen AI 9 HX 370 with Radeon 890M, GTK 4.24.2, on a hidden screen of 1280 by 800 points, while other work ran on the computer. Times move by a third from run to run, memory by 1 MB.

## Many busy windows

`make work` opens windows of one process and fails above the limits. An agent writes 9,000 lines, then draws a box anew 12 times a second. A build writes three lines 60 times a second.

| Case | Work, of one core | Limit | Own memory | Limit |
| :--- | ---: | ---: | ---: | ---: |
| One agent | 1.8 % | 5 % | 16.0 MB | 20 MB |
| Eight agents | 2.7 % | 5 % | 28.7 MB | 40 MB |
| One build | 2.7 % | 5 % | 14.2 MB | 20 MB |
| Eight builds | 4.2 % | 5 % | 19.1 MB | 40 MB |

Own memory is what no other program shares (`Private_Dirty`). An empty GTK window on the same graphics chip has 13.8 MB.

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

## Start and large outputs

From the call until a program in the window has run, the middle of six starts, and 24 MB of plain text, the middle of three runs:

| Terminal | Start | Plain text |
| :--- | ---: | ---: |
| beonux-terminal | 116 ms | 112 MB/s |
| Alacritty 0.17.0 | 82 ms | 65 MB/s |
| Kitty 0.51.1 | 131 ms | 80 MB/s |
| Ghostty 1.4.0 | 198 ms | 81 MB/s |

In five later runs, with more work beside it, beonux-terminal started in 81 to 199 ms and read 60 to 79 MB/s. So take none of these as an order of rank.

## The engine alone

`make bench` reads 8 MB of each kind and takes the best run.

| Text | Speed |
| :--- | ---: |
| Plain | 380 to 463 MB/s |
| Many colours | 134 to 167 MB/s |
| Many languages | 161 to 171 MB/s |
| Lines of one letter | 50 to 56 MB/s |
| A full screen, drawn anew | 981 to 1,015 MB/s |

## Not measured

A real Raspberry Pi, a real screen with the time from a key to the picture, and the use of the battery.
