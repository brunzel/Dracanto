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
    /// Lies behind the future until it is fetched. An edit forgets the future,
    /// but not this: nobody has seen it yet.
    offered: Option<Work>,
}

impl History {
    /// Something is about to change. Within an open step the first state counts.
    pub fn record(&mut self, before: &Work) {
        if self.open.is_some() {
            return;
        }
        self.push(before.clone());
        self.open = Some(std::mem::take(&mut self.future));
    }

    fn push(&mut self, before: Work) {
        if self.past.len() == STEPS {
            self.past.remove(0);
        }
        self.past.push(before);
    }

    /// Whether the open step has changed the chart until now.
    pub fn changing(&self, now: &Work) -> bool {
        let before = self.open.as_ref().and(self.past.last());
        before.is_some_and(|before| before.doc != now.doc)
    }

    /// The next change is a step of its own. A step that led back to where it
    /// began never happened.
    pub fn close(&mut self, now: &Work) {
        let changed = self.changing(now);
        let Some(future) = self.open.take() else {
            return;
        };
        if !changed {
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
        Some(before.after_jump_from(now))
    }

    pub fn redo(&mut self, now: &Work) -> Option<Work> {
        self.close(now);
        let after = self.future.pop().or_else(|| self.offered.take())?;
        self.push(now.clone());
        Some(after.after_jump_from(now))
    }

    /// The rescued edits are in the file now, so no state has them unsaved.
    /// The offer stays as it is: it was not fetched, or it would not be here.
    pub fn rescued_is_saved(&mut self) {
        let open = self.open.iter_mut().flatten();
        let states = self.past.iter_mut().chain(&mut self.future).chain(open);
        states.for_each(|work| work.rescued = false);
    }

    /// Whether redo leads to the offered state now.
    pub fn offers_next(&self) -> bool {
        self.future.is_empty() && self.offered.is_some()
    }

    /// Offer a state that redo leads to when nothing else is left to redo.
    pub fn offer(&mut self, work: Work) {
        self.offered = Some(work);
    }
}
