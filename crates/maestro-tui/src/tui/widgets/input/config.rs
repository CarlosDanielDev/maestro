//! Builder for the canonical `Input` (#963). Lives apart from `core` so the
//! editing engine stays under the file-size cap as options grow (#967).

use super::highlight::HighlightSet;

/// Builder for an [`Input`](super::Input). All fields are optional.
#[derive(Debug, Clone, Default)]
pub struct InputConfig {
    pub(super) placeholder: String,
    pub(super) max_len: Option<usize>,
    pub(super) initial: String,
    pub(super) clipboard: bool,
    pub(super) highlight: Option<HighlightSet>,
}

impl InputConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Hint text shown when the input is empty.
    pub fn placeholder(mut self, p: impl Into<String>) -> Self {
        self.placeholder = p.into();
        self
    }

    /// Cap the total character count. Inserts past the cap are dropped.
    pub fn max_len(mut self, n: usize) -> Self {
        self.max_len = Some(n);
        self
    }

    /// Seed the input with starting text (normalised the same as `set_text`).
    pub fn initial(mut self, s: impl Into<String>) -> Self {
        self.initial = s.into();
        self
    }

    /// Ctrl+V pastes from / Ctrl+C copies the buffer to the system clipboard.
    /// Off (default): both keys do nothing. `Event::Paste` works either way.
    pub fn clipboard(mut self, on: bool) -> Self {
        self.clipboard = on;
        self
    }

    /// Color the text at render time with the #964 engine (refs, mentions,
    /// markdown — see [`HighlightSet`]). Not set (default): plain text, the
    /// same render as before #967. Styling never moves the cursor.
    pub fn highlight(mut self, set: HighlightSet) -> Self {
        self.highlight = Some(set);
        self
    }
}
