// SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! What bash, fish and zsh offer when a person presses Tab. It is made from the text of `--help`,
//! so that it cannot name an option that is not there.

use crate::options::HELP;
use std::fmt::Write;

/// The shells that `--completions` knows.
pub const SHELLS: [&str; 3] = ["bash", "fish", "zsh"];

/// One line of the help.
struct Choice {
    /// `-e`, or `-V` and `--version`.
    names: Vec<&'static str>,
    /// The word that it needs, as the help calls it. Empty without one.
    value: &'static str,
    /// What it does.
    about: &'static str,
}

/// The lines of the help that begin with an option.
fn choices() -> impl Iterator<Item = Choice> {
    HELP.lines().filter_map(|line| {
        let (words, about) = line.strip_prefix("  ")?.split_once("  ")?;
        let (names, others): (Vec<_>, Vec<_>) = words
            .split([' ', ','])
            .filter(|word| !word.is_empty())
            .partition(|word| word.starts_with('-'));
        Some(Choice {
            names,
            value: others.first().copied().unwrap_or_default(),
            about: about.trim_start(),
        })
    })
}

/// The file for one shell, or nothing for a shell that is not known.
#[must_use]
pub fn completions(shell: &str) -> Option<String> {
    match shell {
        "bash" => Some(bash()),
        "fish" => Some(fish()),
        "zsh" => Some(zsh()),
        _ => None,
    }
}

fn bash() -> String {
    let names: Vec<&str> = choices().flat_map(|choice| choice.names).collect();
    let mut text = "_beonux_terminal() {\n    local word=${COMP_WORDS[COMP_CWORD]} i\n    \
        COMPREPLY=()\n    \
        for ((i = 1; i < COMP_CWORD; i++)); do\n        \
        [[ ${COMP_WORDS[i]} != -e ]] || { _command_offset $((i + 1)) 2> /dev/null || \
        mapfile -t COMPREPLY < <(compgen -c -- \"$word\"); return; }\n    \
        done\n    case ${COMP_WORDS[COMP_CWORD - 1]} in\n"
        .to_owned();
    for choice in choices().filter(|choice| !["", "PROGRAM"].contains(&choice.value)) {
        let offer = match choice.value {
            "FOLDER" => "compgen -d -- \"$word\"".to_owned(),
            "SHELL" => format!("compgen -W '{}' -- \"$word\"", SHELLS.join(" ")),
            _ => ":".to_owned(),
        };
        let name = choice.names.join("|");
        let _ = writeln!(text, "    {name}) mapfile -t COMPREPLY < <({offer}) ;;");
    }
    let names = names.join(" ");
    let _ = writeln!(
        text,
        "    *) mapfile -t COMPREPLY < <(compgen -W '{names}' -- \"$word\") ;;\n    esac\n}}\n\
        complete -o filenames -F _beonux_terminal beonux-terminal"
    );
    text
}

fn fish() -> String {
    let mut text = "complete -c beonux-terminal -f\n".to_owned();
    for Choice {
        names,
        value,
        about,
    } in choices()
    {
        let names: String = names
            .iter()
            .map(|name| match name.strip_prefix("--") {
                Some(long) => format!(" -l {long}"),
                None => format!(" -s {}", &name[1..]),
            })
            .collect();
        let offer = match value {
            "" => String::new(),
            "FOLDER" => " -x -a '(__fish_complete_directories)'".to_owned(),
            "PROGRAM" => " -x -a '(__fish_complete_subcommand --fcs-skip=2)'".to_owned(),
            "SHELL" => format!(" -x -a '{}'", SHELLS.join(" ")),
            _ => " -x".to_owned(),
        };
        let _ = writeln!(
            text,
            "complete -c beonux-terminal{names}{offer} -d '{about}'"
        );
    }
    text
}

fn zsh() -> String {
    let mut text = "#compdef beonux-terminal\n_arguments -s \\\n".to_owned();
    for Choice {
        names,
        value,
        about,
    } in choices()
    {
        let offer = match value {
            "" => String::new(),
            "FOLDER" => ":folder:_files -/".to_owned(),
            "PROGRAM" => ":*:::program:_normal".to_owned(),
            "SHELL" => format!(":shell:({})", SHELLS.join(" ")),
            other => format!(":{}: ", other.to_lowercase()),
        };
        for name in names {
            let _ = writeln!(text, "    '{name}[{about}]{offer}' \\");
        }
    }
    text.push_str("    && return 0\n");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_of_the_help_is_offered_in_each_shell() {
        let names: Vec<_> = choices().flat_map(|choice| choice.names).collect();
        assert_eq!(
            names.len(),
            HELP.matches("\n  -").count() + HELP.matches(", --").count()
        );
        assert!(names.contains(&"-e") && names.contains(&"--completions"));
        for shell in SHELLS {
            let text = completions(shell).unwrap();
            for name in &names {
                let name = if shell == "fish" {
                    name.trim_start_matches('-')
                } else {
                    name
                };
                assert!(text.contains(name), "{shell} does not offer {name}");
            }
            assert!(text.contains("bash fish zsh"), "{text}");
        }
        assert_eq!(completions("cmd"), None);
    }

    #[test]
    fn no_text_of_the_help_can_end_a_word_of_a_shell() {
        for Choice { about, .. } in choices() {
            assert!(
                !about.is_empty() && !about.contains(['\'', '[', ']', ':', '\\']),
                "{about}"
            );
        }
    }
}
