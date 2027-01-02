# Changelog

All notable changes to this project will be documented in this file.

## [0.0.1] - Unreleased

### Highlights

* **Made for busy windows**: eight windows with a busy agent each take about 3 % of one processor core. Eight shells that wrote without a pause took about 4 %, and about 6 % while one of them was watched.
* **Commands as blocks**: each command stands with its answer, and you can jump from one to the next.
* **The shell that you know**: zsh, bash and fish are tested at every change. Eleven more were tried by hand, and so was tmux.

### Changes

- The menu behind the b is short: new tab, new window, another shell, the guide, a window on the app and the way out. The other commands keep their keys and their buttons.
- Ctrl Shift F1 opens the guide inside the app, in English or French. Ctrl Shift Q closes all windows, and each asks first if a command still runs.
- Press the name of a session twice to rename it.
- Programs in tabs that nobody sees wake the terminal about half as often. 64 agents in tabs cost a third less work, and no program becomes slower by it.
- When a program cannot start, the window says why in plain words, and can open a shell in its place. A file that may not run closed its window without a word before.
- Terminal is under GPL 3.0 or later, as the other Beonux apps are. Its engine, `session/`, `border/`, its tests and its scripts stay under MIT or Apache 2.0.
- A list at the left shows your sessions by project once there are two. Who needs you stands at the top, and a sign says what each program does. It replaces the tabs at the top of the window.
- Give a session a name of your own, and drag it to another place in the list. Both come back after a restart.
- Each shell is a card with its name, its folder and the program that runs.
- Programs can say whether they work, wait for you, are done or have failed, with OSC 7501. Programs such as AI agents use it, and without it there is no sign.
- A screen reader gets the text that a shell shows, the place of the cursor and what is new, and a name for each shell and for the list. It got only the names of buttons.
- No line is cut in half at the top of a shell any more.
- The name of a tab and the text of a notice are always shown as they read.
- A program that tells titles and signs without a pause takes about a fifth of the work it took, and the list shows ten of them a second.
- A shell keeps its columns when the text size of the desktop changes. Its letters could count as one pixel wide.
- A tab or a notice names a program only where the command leaves no doubt which word it is.
- Two new pages: where to find what in the code, and what a program in the terminal could try and what stops it.
- A window also comes when the one before is just closing and the desktop does not answer at the same time.
- A window that gets narrow for a moment keeps its whole history. A quarter of the screen threw away half of it, and it did not come back with the width.
- A terminal that is started at the very moment when the last one closes opens its window. It ended without a word.
- Who comes back to a window while the search field has the keyboard sees what is new at once. It could take a second.
- The list, search, menus, questions and the letters of the shell follow the text size that a person has chosen for the desktop.
- Shells and windows that nobody uses draw together once a second when programs write very much. That takes about 4 % of a core for eight shells, and took over 6.
- Give the memory back that one page of very wide lines has needed.
- The first window after the installation takes 13 MB, like every later one, and no longer 53, when the desktop has run `beonux-terminal --prepare-graphics` before. Beonux does so after the sign-in.
- Pack the lines above the screen to about a fifth, and keep one store of memory for all threads. Eight shells that wrote without a pause for 20 minutes take 18 MB, and took 26. Every line is still kept.
- Keep the text that you read in sight when the window gets another width, and what is marked in its place. Both stayed at the number of a row, where other text stood afterwards.
- Show the words of each button whole in the question before closing. "Close" stood on two lines with small letters.
- Tell the desktop that the question before closing belongs to the terminal.
- Keep the memory level when programs write for a long time. The lines above the screen took up to twice of what they need.
- The window comes also when the portal of the desktop does not answer. It waited for it without a word.
- The code of conduct names an address for a private report.
- Write the time of a command with a comma in French.
- Keep the search over its own shell, and every button whole, in a window as small as a quarter of a small screen.
- Sign notices with the name Terminal, and no longer with that of the program.
- Open the keyboard on the screen only for a tap at the prompt, and no longer for one on the empty part above it.
- Show what a program tells you while you look elsewhere, such as an AI agent that waits: a notice on the desktop, and a sign in the list, also for its progress. A long command tells its end by itself. `notices = no` keeps them off the desktop.
- Divide a tab between several shells, beside and below each other, by keys, menu, mouse or touch.
- Hear all hidden tabs in one common round. 64 tabs with a busy agent in each take 2 to 4 % of a core, and took 9 to 15.
- Draw less on a slow processor, so that the work stays near 5 % of a core: reading what programs write now counts, and windows in the background wait up to 987 milliseconds when the work runs short.
- Bring the windows, tabs and folders back after a restart or crash. The text comes back too with `keep-text = yes`; without it, nothing that programs wrote is on the disk.
- Show pictures that programs send, in the way of Kitty or as Sixel, also in tmux. No program can make the terminal open a file for it.
- Tell programs the size of the letters without the empty sides of the window, so that pictures have the right size.
- Use the darker accent of Beonux in light, and the lighter quiet text in dark.
- Digits have one width, so a number that changes moves nothing beside it. A test holds every size of letters to the golden steps of Beonux.
- Show no setting before a command, such as `TOKEN=…`, in a notice, the list or a title. It may be a password.
- Show the name of a folder without signs that turn the text around.
- Go on working while the folder of another computer does not answer.
- Hear the bell of a window that is covered.
- Show the answer to a key at once. In a trial it stood in the window after 1 millisecond, and after 50 before.
- Start the shell while the window still opens. In a trial a program ran 68 milliseconds after the call, and after 88 before.
- Read large outputs faster: colours at twice the speed, plain text and other languages at half as much again.
- The packages carry the licence texts of all crates inside the program, as most of them ask.
- Many windows no longer end the terminal when the system allows few open files. It raises its limit, and refuses a window or a tab for which there is no room. It tells so once, and keeps enough files free for that.
- A program that asks without end and never reads the answers no longer fills the memory. It loses the answers that it leaves unread.
- A release names its parts in a second language too: CycloneDX 1.6 beside SPDX, made from the same list.
- The text of a release has the layout of the organisation: highlights, changes, checksums.
- Every command on the pages is held against the help of the programs, so none of them can get old unseen.
- Offer every option on Tab in bash, fish and zsh. `--completions` prints the texts, made from the one of `--help`. `-V` and `-h` work.
- Add a recipe for Fedora, and try every package in a clean Arch, Debian, Fedora and Ubuntu. Each direct dependency has its reason, and a check keeps it so.
- [VERIFYING.md](docs/VERIFYING.md) shows how to check a signature, with the keys in `KEYS.asc`. A job builds the development container from nothing and runs every test in it.
- Add the engine: it reads what programs write, and keeps the screen, 10,000 lines of history and the commands. It uses no other crate and no unsafe code.
- Add a first app for the Mac, in `macos/`. No release has it yet.
- Add a border for programs in C and Swift, such as the Mac app: `border/include/beonux_terminal.h`.
- Add the session: it starts a program in a terminal of its own, and teaches bash and zsh to mark their commands. fish and Nushell do so by themselves.
- Add the window, Beonux Terminal: tabs, a search, light and dark, English and French, by mouse, touch and keyboard.
- Show each command with its output as one block, with its result and its time, and copy it or run it again from there.
- Change the size of the letters from the number pad too, and with Ctrl and 0 on a French keyboard, which has à there.
- Say "Stopped", not "Failed", of a command that you end with Control and C, and let go of a chosen block with Escape.
- Make letters larger with one press of the key, also on a screen where one point more leaves them as wide as before.
- Use less of the processor with many busy windows: a window that nobody uses collects what its program writes for a little longer.
- Look for the files of the shells in the package or in your own data folder only, and no more in the folder where the program was built.
- Add a user manual, the plan, and the reasons for three decisions.
- Add a manual page, `make uninstall`, another prefix, recipes for Arch, Debian and Ubuntu, and a trial of a release with checksums and a list of parts.
- Ask with the buttons of all Beonux apps before a running command is stopped. Return and Escape keep it.
- Keep every text readable: at least 7 to 1 in contrast, whatever colours a program chooses from the usual ones, and also when it asks for faint letters.
- Hold the drawing of all windows together below 5 percent of one processor core. Reading very much output comes on top. Windows in the background are drawn less often.
- Read a file with settings, `~/.config/beonux-terminal/settings`, and take each change at once: letters, font, lines and theme.
- Keep the window open after its program has ended with `--hold`, until a key is pressed.
- Tell a program when the theme changes between light and dark, if it asks (mode 2031).
- Answer a key within a few milliseconds also in a window that the desktop does not yet call the one in use.
- Show letters whole on screens of double density, where GTK cut off the upper row of some.
- Draw the logo of Beonux itself, so that no other system puts its own in that place.
- Give Control and Shift with A, C, F, S, V, X and Z to an editor that sets the variable `beonux_editor`.
- Keep each line of the history in less memory: its colours take a third of the room.
- Mark text with a finger: rest on a word, and move on to take more. One that swipes only scrolls. A tap reaches a program that asks for the mouse.
- Keep the prompt whole in zsh and bash after a program was killed, and show blocks in a restricted bash too.
- Let Control and C stop a program also when a script has started the terminal in the background.
- Prove four rules with Lean: the length of the history, the time for drawing, lines in a new width, and pasted text.
- Draw the sign of a terminal (U+F489) that some prompts and bars use, which only fonts for programmers have.
- Mark the commands of bash and zsh also where no package has put the files for them.
