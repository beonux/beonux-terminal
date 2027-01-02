// SPDX-License-Identifier: MIT OR Apache-2.0
//! Blocks: a command together with its output, as the shell marks them (OSC 133).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The most blocks that are kept. The oldest go first.
const MOST: usize = 10_000;
/// The most characters of a command that are kept, for its title.
const LONGEST: usize = 4096;

/// How far a block has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The shell waits for a command.
    Asking,
    /// The command runs since this moment.
    Running(Instant),
    /// The command has ended.
    Ended {
        /// The number it ended with, if the shell has told it. 0 means that all went well.
        exit: Option<i32>,
        /// How long it ran.
        time: Duration,
    },
}

/// One command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// Lines carry this number in their marks.
    pub number: u32,
    /// What was typed. Empty until it runs.
    pub command: String,
    /// The folder it ran in, if the shell has told it.
    pub folder: Option<String>,
    /// How far it has come.
    pub stage: Stage,
}

/// The blocks of a session, in their order.
#[derive(Debug, Default)]
pub struct Blocks {
    blocks: VecDeque<Block>,
    last: u32,
}

impl Blocks {
    /// Begins a block and says its number. A block that never ran a command makes room.
    pub fn begin(&mut self, folder: Option<String>) -> u32 {
        if self.last().is_some_and(|last| last.stage == Stage::Asking) {
            self.blocks.pop_back();
        }
        // A program that never ends its command cannot leave it running for ever.
        self.end(None, Instant::now());
        self.last = self.last.checked_add(1).unwrap_or(1);
        let stage = Stage::Asking;
        self.blocks.push_back(Block {
            number: self.last,
            command: String::new(),
            folder,
            stage,
        });
        if self.blocks.len() > MOST {
            self.blocks.pop_front();
        }
        self.last
    }

    /// The command of the last block begins to run.
    pub fn run(&mut self, command: &str, now: Instant) {
        if let Some(block) = self
            .blocks
            .back_mut()
            .filter(|block| block.stage == Stage::Asking)
        {
            block.command = command.chars().take(LONGEST).collect();
            block.stage = Stage::Running(now);
        }
    }

    /// The command of the last block has ended.
    pub fn end(&mut self, exit: Option<i32>, now: Instant) {
        let Some(block) = self.blocks.back_mut() else {
            return;
        };
        if let Stage::Running(start) = block.stage {
            let time = now.saturating_duration_since(start);
            block.stage = Stage::Ended { exit, time };
        }
    }

    /// The block with this number.
    #[must_use]
    pub fn numbered(&self, number: u32) -> Option<&Block> {
        self.blocks
            .iter()
            .rev()
            .find(|block| block.number == number)
    }

    /// The block that the shell is in.
    #[must_use]
    pub fn last(&self) -> Option<&Block> {
        self.blocks.back()
    }

    /// How many blocks are kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Whether no block has been recorded yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The block at `index` in chronological order.
    #[must_use]
    pub fn at(&self, index: usize) -> Option<&Block> {
        self.blocks.get(index)
    }
}
