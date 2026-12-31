// SPDX-License-Identifier: MIT OR Apache-2.0
//! What a program tells a person who looks at another tab.

use gtk::prelude::*;

use crate::acts::act;
use crate::stage::Stage;

/// The place of the first tab in the bar.
fn first(stage: &Stage) -> gtk::Widget {
    let mut waiting: Vec<gtk::Widget> = vec![stage.window.window.clone().upcast()];
    while let Some(widget) = waiting.pop() {
        if widget.has_css_class("tab") {
            return widget;
        }
        let children = std::iter::successors(widget.last_child(), WidgetExt::prev_sibling);
        waiting.extend(children);
    }
    panic!("no tab");
}

fn line(stage: &Stage) -> gtk::ProgressBar {
    let named = first(stage)
        .first_child()
        .and_then(|title| title.first_child());
    let line = named.and_then(|named| named.last_child());
    line.and_downcast().expect("a line for the progress")
}

pub fn marks_a_tab_with_a_notice() {
    let stage = Stage::new("news", "$ ");
    let command = "sleep 0.5; printf '\\e]777;notify;Claude;It waits\\a'\r";
    stage.view().write(command.as_bytes().to_vec());
    act(&stage, "new-tab");
    stage.wait("mark", |stage| first(stage).has_css_class("news"));
    stage.shoot("news");
    act(&stage, "next-tab");
    assert!(!first(&stage).has_css_class("news"), "somebody has seen it");
}

pub fn shows_the_progress_in_the_tab() {
    let stage = Stage::new("progress", "$ ");
    assert!(!line(&stage).is_visible());
    let command = "printf '\\e]9;4;1;38\\a'; read -r; printf '\\e]9;4;2;50\\a'; read -r\r";
    stage.view().write(command.as_bytes().to_vec());
    stage.wait("a line", |stage| line(stage).is_visible());
    assert!((line(&stage).fraction() - 0.38).abs() < 0.001);
    stage.shoot("progress");
    // Also behind another tab.
    let view = stage.view();
    act(&stage, "new-tab");
    view.write(b"\r".to_vec());
    stage.wait("the fault", |stage| line(stage).has_css_class("failed"));
    act(&stage, "next-tab");
    stage.view().write(b"\r".to_vec());
    stage.wait("no line", |stage| !line(stage).is_visible());
}
