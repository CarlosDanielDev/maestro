//! The ⌃K palette-only commands (#1255, #1265), out of
//! `registry_screens.rs` to keep it under the file-size cap (#1648).

use crate::tui::app::TuiMode;

/// A ⌃K palette command with no global key (#1255). `Network`: diagnostics
/// moved off Home (§02). The rest are the retired Shift globals `Q` `M` `C`
/// `P` (#1265); `CompleteModal` opens Settings (Theme › `modal_on_complete`).
/// `PrPipeline` (#1280) opens the Dashboard on its first pending PR row,
/// where ⏎ ⏎ retries; it writes nothing itself. `AgentGraph` (#1280) was
/// Overview's `g`; since #1292 it opens Dashboard › Deps › files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteCommand {
    Network,
    /// The TurboQuant panel: opens Dashboard › Tokens (#1289).
    Turboquant,
    CompleteModal,
    ReviewConcerns,
    PrPipeline,
    AgentGraph,
    /// Code health, `TuiMode::Sanitize` (#1276): the local scan, no AI.
    CodeHealth,
    /// Copy the focused `Input` (#1648). Listed only when that field has
    /// the clipboard on; there is no copy chord (⌃C stays exit, #1260).
    CopyInput,
}

/// The key that runs a palette command outside the palette, and the one
/// screen it works on; the palette shows it there only.
pub type KeyOn = Option<(&'static str, TuiMode)>;

pub const PALETTE_COMMANDS: &[(&str, PaletteCommand, KeyOn)] = &[
    ("network", PaletteCommand::Network, None),
    (
        "TurboQuant (Dashboard › Tokens)",
        PaletteCommand::Turboquant,
        Some(("t", TuiMode::Dashboard)),
    ),
    (
        "session-complete modal (Settings)",
        PaletteCommand::CompleteModal,
        None,
    ),
    ("review concerns", PaletteCommand::ReviewConcerns, None),
    (
        "retry PR (Dashboard PR pipeline)",
        PaletteCommand::PrPipeline,
        None,
    ),
    (
        "agent graph (Deps › files)",
        PaletteCommand::AgentGraph,
        None,
    ),
    ("code health (local scan)", PaletteCommand::CodeHealth, None),
    ("copy input", PaletteCommand::CopyInput, None),
];
