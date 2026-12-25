//! Undo and redo.

use super::edit::Work;

/// Enough for a long evening; a chart of 1,000 notes takes about 100 kB.
const STEPS: usize = 200;

/// Charts before and after the current one. Whole copies cannot forget a detail
/// that an edit changed.
#[derive(Clone, Debug, Default)]
pub(super) struct History {
    past: Vec<Work>,
    future: Vec<Work>,
    /// The last step still takes in what comes: a held key, a drag, or a
    /// syllable that is being typed. Holds the future from before the step.
    open: Option<Vec<Work>>,
}

impl History {
    /// Something is about to change. Within an open step the first state counts.
    pub fn record(&mut self, before: &Work) {
        if self.open.is_some() {
            return;
        }
        if self.past.len() == STEPS {
            self.past.remove(0);
        }
        self.past.push(before.clone());
        self.open = Some(std::mem::take(&mut self.future));
    }

    /// The next change is a step of its own. A step that led back to where it
    /// began never happened.
    pub fn close(&mut self, now: &Work) {
        let Some(future) = self.open.take() else {
            return;
        };
        if self.past.last().is_some_and(|before| before.doc == now.doc) {
            self.past.pop();
            self.future = future;
        }
    }

    /// Take back the open step as if it had never happened.
    pub fn cancel(&mut self) -> Option<Work> {
        self.future = self.open.take()?;
        self.past.pop()
    }

    pub fn undo(&mut self, now: &Work) -> Option<Work> {
        self.close(now);
        let before = self.past.pop()?;
        self.future.push(now.clone());
        Some(before)
    }

    pub fn redo(&mut self, now: &Work) -> Option<Work> {
        self.close(now);
        let after = self.future.pop()?;
        self.past.push(now.clone());
        Some(after)
    }

    /// Offer a state that redo leads to.
    pub fn offer(&mut self, work: Work) {
        self.future = vec![work];
    }
}
