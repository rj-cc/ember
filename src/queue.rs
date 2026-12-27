use std::path::PathBuf;

use rand::Rng;

use crate::db::RepeatMode;

/// Manages the active playback queue, shuffle state, and repeat mode.
#[derive(Clone, Debug, Default)]
pub struct PlayQueue {
    pub items: Vec<PathBuf>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat_mode: RepeatMode,
}

impl Default for RepeatMode {
    fn default() -> Self {
        RepeatMode::Off
    }
}

impl PlayQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_queue(&mut self, items: Vec<PathBuf>, start_index: Option<usize>) {
        self.items = items;
        self.current_index = start_index.filter(|&i| i < self.items.len());
    }

    pub fn enqueue(&mut self, path: PathBuf) {
        self.items.push(path);
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        self.items.remove(index);
        if self.items.is_empty() {
            self.current_index = None;
        } else if let Some(curr) = self.current_index {
            if index < curr {
                self.current_index = Some(curr - 1);
            } else if index == curr {
                self.current_index = Some(curr.min(self.items.len() - 1));
            }
        }
    }

    pub fn move_up(&mut self, index: usize) {
        if index == 0 || index >= self.items.len() {
            return;
        }
        self.items.swap(index - 1, index);
        if self.current_index == Some(index) {
            self.current_index = Some(index - 1);
        } else if self.current_index == Some(index - 1) {
            self.current_index = Some(index);
        }
    }

    pub fn move_down(&mut self, index: usize) {
        if index + 1 >= self.items.len() {
            return;
        }
        self.items.swap(index, index + 1);
        if self.current_index == Some(index) {
            self.current_index = Some(index + 1);
        } else if self.current_index == Some(index + 1) {
            self.current_index = Some(index);
        }
    }

    /// Moves the item at `from` so that it ends up at index `to` (drag-and-drop reorder).
    /// Keeps `current_index` pointing at the same track.
    pub fn move_to(&mut self, from: usize, to: usize) {
        let len = self.items.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        if let Some(curr) = self.current_index {
            let new_curr = if curr == from {
                to
            } else if from < curr && curr <= to {
                curr - 1
            } else if to <= curr && curr < from {
                curr + 1
            } else {
                curr
            };
            self.current_index = Some(new_curr);
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.current_index = None;
    }

    pub fn current(&self) -> Option<&PathBuf> {
        self.current_index.and_then(|i| self.items.get(i))
    }

    /// Peeks the next track path without advancing `current_index` (used for gapless preload).
    pub fn peek_next(&self) -> Option<PathBuf> {
        if self.items.is_empty() {
            return None;
        }
        let curr = self.current_index?;
        match self.repeat_mode {
            RepeatMode::One => self.items.get(curr).cloned(),
            RepeatMode::All => Some(self.items[(curr + 1) % self.items.len()].clone()),
            RepeatMode::Off => self.items.get(curr + 1).cloned(),
        }
    }

    /// Advances to the next track according to shuffle & repeat mode.
    pub fn advance_next(&mut self, manual: bool) -> Option<PathBuf> {
        if self.items.is_empty() {
            return None;
        }
        let curr = match self.current_index {
            Some(c) => c,
            None => {
                self.current_index = Some(0);
                return self.items.first().cloned();
            }
        };

        if !manual && self.repeat_mode == RepeatMode::One {
            return self.items.get(curr).cloned();
        }

        if self.shuffle && self.items.len() > 1 {
            let mut rng = rand::rng();
            let mut next = rng.random_range(0..self.items.len());
            if next == curr {
                next = (curr + 1) % self.items.len();
            }
            self.current_index = Some(next);
            return self.items.get(next).cloned();
        }

        if curr + 1 < self.items.len() {
            self.current_index = Some(curr + 1);
            self.items.get(curr + 1).cloned()
        } else if self.repeat_mode == RepeatMode::All {
            self.current_index = Some(0);
            self.items.first().cloned()
        } else {
            None
        }
    }

    /// Moves to the previous track in the queue.
    pub fn step_prev(&mut self) -> Option<PathBuf> {
        if self.items.is_empty() {
            return None;
        }
        let curr = self.current_index?;
        if curr > 0 {
            self.current_index = Some(curr - 1);
            self.items.get(curr - 1).cloned()
        } else if self.repeat_mode == RepeatMode::All {
            let last = self.items.len() - 1;
            self.current_index = Some(last);
            self.items.get(last).cloned()
        } else {
            self.items.get(curr).cloned()
        }
    }
}
