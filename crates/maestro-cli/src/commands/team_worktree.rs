//! #1520: each issue of a headless `team launch` runs in its own worktree,
//! made by the session path's [`WorktreeManager`], never in the checkout
//! maestro was started in.

use crate::orchestration::dispatch::{DispatchContext, dispatch_subagent};
use crate::orchestration::primitives::{NextStep, make_machine};
use crate::orchestration::types::{Primitive, TeamOutput};
use crate::session::worktree::{WorktreeManager, one_line};
use crate::work::wip_save::kept_message;

/// Run `issue`'s primitive machine in worktree `issue-<n>` on branch
/// `maestro/issue-<n>`; no worktree, no run. At the end, the worktree's
/// uncommitted files are committed locally on that branch and the worktree
/// is removed, or kept when they cannot be saved. Returns the outcome and
/// the line the user sees about the work left, if any.
pub(crate) async fn run_in_issue_worktree(
    worktrees: &(dyn WorktreeManager + Sync),
    ctx: DispatchContext,
    primitive: Primitive,
    issue: u64,
) -> (Result<TeamOutput, String>, Option<String>) {
    let slug = format!("issue-{issue}");
    let branch = format!("maestro/{slug}");
    let path = match worktrees.create(&slug) {
        Ok(path) => path,
        Err(e) => {
            let reason = one_line(&format!("{e:#}"));
            return (
                Err(format!("worktree failed, team not started: {reason}")),
                None,
            );
        }
    };
    let ctx = ctx.in_worktree(path.clone());
    let result = run_machine(&ctx, primitive, issue)
        .await
        .map(|()| TeamOutput::Pr {
            number: issue,
            branch: branch.clone(),
        });
    let notice = match worktrees.save_wip(&slug, issue) {
        Ok(saved) => {
            // Best effort: `remove` keeps a branch holding unpushed work.
            let _ = worktrees.remove(&slug);
            saved.describe(&branch)
        }
        Err(reason) => Some(kept_message(&path, &reason)),
    };
    (result, notice)
}

/// Drive the machine to its end, one `dispatch_subagent` per step.
async fn run_machine(
    ctx: &DispatchContext,
    primitive: Primitive,
    issue: u64,
) -> Result<(), String> {
    let mut machine = make_machine(primitive, issue);
    loop {
        match machine.next() {
            NextStep::Dispatch { role, instructions } => {
                let result = dispatch_subagent(ctx, role, &instructions).await;
                machine.advance(role, result);
            }
            NextStep::Done { .. } => return Ok(()),
            NextStep::Fail { reason } => return Err(reason),
        }
    }
}

#[cfg(all(test, unix))]
#[path = "team_worktree_tests.rs"]
mod tests;
