// SPDX-License-Identifier: MIT OR Apache-2.0
//! The real window with real shells, on a screen that nobody sees.
//!
//! With `SHOTS=FOLDER` some steps also save what the window looks like.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "support/about.rs"]
mod about;
#[path = "support/acts.rs"]
mod acts;
#[path = "support/day.rs"]
mod day;
#[path = "support/lists.rs"]
mod lists;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/news.rs"]
mod news;
#[path = "support/pictures.rs"]
mod pictures;
#[path = "support/pointer.rs"]
mod pointer;
#[path = "support/questions.rs"]
mod questions;
#[path = "support/shared.rs"]
mod shared;
#[path = "support/stage.rs"]
mod stage;

const TRIES: [(&str, fn()); 56] = [
    (
        "a screen reader gets the text",
        lists::is_read_by_a_screen_reader,
    ),
    ("a pointer changes the list", lists::is_changed_by_a_pointer),
    ("a name by hand stays", lists::takes_a_name_by_hand),
    (
        "a name stays with another session",
        lists::keeps_a_name_when_another_session_is_chosen,
    ),
    (
        "a session moves in the list",
        lists::moves_a_session_in_the_list,
    ),
    (
        "the handle of the desktop stays free",
        lists::leaves_the_handle_of_the_desktop_free,
    ),
    (
        "a line of the list fits a finger",
        lists::has_lines_for_a_finger,
    ),
    (
        "a program hears of its new size once",
        lists::tells_a_program_its_new_size_once,
    ),
    (
        "the list is walked through with the keys",
        lists::is_walked_through_with_the_keys,
    ),
    (
        "no line is cut in half",
        looks::shows_whole_lines_only_at_the_end,
    ),
    ("a working day", day::shows_a_working_day),
    (
        "signs say what programs say",
        news::shows_what_a_program_does,
    ),
    (
        "a prompt that moves is still tapped",
        acts::taps_while_the_window_changes,
    ),
    ("the window looks as it was drawn", looks::as_drawn),
    ("a person types and pastes", acts::types),
    (
        "the answer to a key is there with the key",
        acts::has_the_answer_with_the_key,
    ),
    ("control and c stops a command", acts::stops_with_control),
    ("marked text is copied", acts::marks_and_copies),
    (
        "a tapped block is copied and runs again",
        acts::chooses_a_block,
    ),
    (
        "the keyboard walks over the blocks",
        acts::walks_over_blocks,
    ),
    ("a text is found and shown", acts::finds),
    ("typing returns to the end", acts::scrolls_and_returns),
    (
        "a new width keeps the text in sight",
        lists::keeps_the_text_in_sight,
    ),
    (
        "a new tab begins in the same folder",
        acts::opens_and_closes_tabs,
    ),
    (
        "a busy tab asks before it closes",
        questions::asks_before_it_stops_a_command,
    ),
    (
        "letters grow and shrink",
        looks::changes_the_size_of_letters,
    ),
    (
        "the letters follow the text size of the desktop",
        looks::grows_with_the_text_size_of_the_desktop,
    ),
    (
        "each shortcut means one thing",
        acts::gives_each_shortcut_one_meaning,
    ),
    (
        "the list comes with the second session",
        looks::has_a_list_with_the_second_session,
    ),
    (
        "the session in use stays in sight",
        looks::rolls_to_the_session_in_use,
    ),
    (
        "everything fits in a quarter",
        looks::fits_a_quarter_of_a_small_screen,
    ),
    (
        "the largest letters fit in a quarter",
        looks::fits_with_the_largest_letters,
    ),
    ("large letters are whole", looks::shows_large_letters_whole),
    ("a held window waits for a key", acts::waits_after_the_end),
    (
        "an editor has its letters",
        acts::gives_letters_to_an_editor,
    ),
    ("a changed file counts at once", acts::reads_its_file_again),
    (
        "only the prompt opens the keyboard",
        acts::knows_what_a_finger_means,
    ),
    ("a finger that rests marks", acts::marks_with_a_finger),
    ("a finger reaches a program", acts::taps_in_a_program),
    (
        "the keyboard returns after a menu",
        acts::types_on_after_a_menu,
    ),
    (
        "a program has the mouse if it asks",
        acts::gives_the_mouse_to_a_program,
    ),
    (
        "a notice marks a tab that nobody sees",
        news::marks_a_tab_with_a_notice,
    ),
    (
        "a tab shows the progress",
        news::shows_the_progress_in_the_list,
    ),
    ("shells share a tab", shared::shares_a_tab_between_shells),
    (
        "who comes back sees the end at once",
        shared::shows_the_end_to_who_comes_back,
    ),
    (
        "who comes back to a search sees the end at once",
        shared::shows_the_end_to_who_searches,
    ),
    ("a border moves", shared::moves_the_border_between_shells),
    ("one shell alone", shared::shows_one_shell_alone),
    ("a shell of a tab closes", shared::closes_one_shell_of_a_tab),
    ("programs show pictures", pictures::shows_what_programs_send),
    (
        "text goes over a picture",
        pictures::goes_where_text_is_written,
    ),
    ("a window comes back", shared::brings_a_window_back),
    ("the app tells about itself", about::tells_about_itself),
    ("two presses rename", about::renames_with_two_presses),
    ("a shell takes the place", about::gives_a_shell_in_its_place),
    ("the way out asks", about::leaves_only_when_nothing_is_lost),
];

fn main() {
    let wanted: Vec<String> = std::env::args()
        .skip(1)
        .filter(|word| !word.starts_with('-'))
        .collect();
    // Without it the windows would open in front of the person who works here, with their own files.
    if std::env::var_os("BEONUX_HIDDEN").is_none() {
        eprintln!("Run this with scripts/hidden_screen.sh, as make window does.");
        std::process::exit(2);
    }
    gtk::init().expect("the hidden screen");
    for (name, run) in TRIES {
        if wanted.is_empty() || wanted.iter().any(|word| name.contains(word.as_str())) {
            let start = std::time::Instant::now();
            run();
            println!("ok  {name} ({} ms)", start.elapsed().as_millis());
        }
    }
}
