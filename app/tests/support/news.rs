// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a program tells a person who looks at another tab.

use gtk::prelude::*;

use crate::acts::act;
use crate::stage::{find, Stage};

/// The line of this session in the list, counted from above.
fn line(stage: &Stage, at: usize) -> gtk::Widget {
    let number = stage.window.order()[at];
    stage.window.line(number).expect("a line")
}

/// The sign in this line, as the style sheet knows it.
fn sign(stage: &Stage, at: usize) -> Vec<String> {
    let sign = find(&line(stage, at), "sign").filter(WidgetExt::is_visible);
    let names = sign.map(|sign| sign.css_classes()).unwrap_or_default();
    let names = names.iter().map(ToString::to_string);
    names.filter(|name| name != "sign").collect()
}

pub fn marks_a_tab_with_a_notice() {
    let stage = Stage::new("news", "$ ");
    let command = "sleep 0.5; printf '\\e]777;notify;Claude;It waits\\a'\r";
    stage.view().write(command.as_bytes().to_vec());
    act(&stage, "new-tab");
    stage.wait("mark", |stage| line(stage, 0).has_css_class("news"));
    stage.shoot("news");
    act(&stage, "next-tab");
    assert!(
        !line(&stage, 0).has_css_class("news"),
        "somebody has seen it"
    );
}

pub fn shows_the_progress_in_the_list() {
    let stage = Stage::new("progress", "$ ");
    let view = stage.view();
    act(&stage, "new-tab");
    let command = "printf '\\e]9;4;1;38\\a'; read -r; printf '\\e]9;4;2;50\\a'; read -r\r";
    view.write(command.as_bytes().to_vec());
    stage.wait("a sign", |stage| sign(stage, 0) == ["works", "half"]);
    stage.shoot("progress");
    view.write(b"\r".to_vec());
    stage.wait("the fault", |stage| sign(stage, 0) == ["failed"]);
    view.write(b"\r".to_vec());
    stage.wait("no sign", |stage| sign(stage, 0).is_empty());
}

/// Who needs a person goes to the top, and comes back when it goes on.
pub fn shows_what_a_program_does() {
    let stage = Stage::new("states", "$ ");
    act(&stage, "new-tab");
    let (view, number) = (stage.view(), stage.window.tab().unwrap().number);
    stage.wait("its shell", Stage::has_prompt);
    act(&stage, "next-tab");
    let first = stage.window.tab().unwrap().number;
    let says = |state: &str| {
        let order = format!("printf '\\e]7501;state={state}:app=x\\a'; read -r\r");
        view.write(order.into_bytes());
    };
    says("working");
    stage.wait("work", |stage| sign(stage, 1) == ["works"]);
    assert_eq!(stage.window.order(), [first, number]);
    view.write(b"\r".to_vec());
    stage.wait("the end", |stage| sign(stage, 1).is_empty());
    says("blocked:kind=permission");
    stage.wait("the top", |stage| stage.window.order() == [number, first]);
    assert_eq!(sign(&stage, 0), ["needs"]);
    view.write(b"\r".to_vec());
    stage.wait("its place", |stage| stage.window.order() == [first, number]);
    says("done");
    stage.wait("the work done", |stage| sign(stage, 1) == ["done"]);
    act(&stage, "next-tab");
    assert!(sign(&stage, 1).is_empty(), "somebody has seen it");
}
