# Spec 03: Remote trigger

A scheduled task in the cloud that takes one small item from the backlog, runs it through the factory and opens a PR, with your laptop closed.

Status: approved on 2026-12-13. Claude Code behavior checked against its [docs](https://code.claude.com/docs/en/routines) on 2026-12-13. Build [spec 02](02-factory.md) first.

## Scope

In: one scheduled task, a `/factory remote` command that only ever opens a PR, and one small backlog item to try it on.

Out: API and GitHub triggers, more than one job per run, merging from the cloud, hosted CI, showing cloud jobs on the local dashboard.

Claude Code calls these **scheduled tasks**. They used to be called routines, and they are in research preview, so details may change.

## The loop

```text
  weekly schedule, or Run now
              │
              ▼
  ┌───────────────────────┐   factory PR open,    ┌──────┐
  │    /factory remote    ├──────────────────────►│ stop │
  │  in a cloud session   │   or backlog empty    └──────┘
  └───────────┬───────────┘
              ▼
  ┌───────────────────────┐
  │ spec, build, 4 reviews│   same agents as spec 02
  │     and approver      │
  └─────┬───────────┬─────┘
        │           │
  MERGE │ or PR     │ ESCALATE
        ▼           ▼
     ┌────┐   ┌───────────┐
     │ PR │   │  report,  │
     │    │   │ no push   │
     └─┬──┘   └───────────┘
       ▼
  you merge it on GitHub
```

## The example task

This line is in `factory/backlog.md`. It has to be on `main`, because that is what the cloud session clones:

```markdown
- [ ] **007-skip-link**: Add a "Skip to links" link as the first thing a keyboard user reaches on the profile page. It is hidden until it has focus.
```

It is small, low risk and easy to check by pressing Tab. It should end as one PR with a few lines of markup, a style and a test.

## `/factory remote`

A new row in the `SKILL.md` command table. It works like `/factory next`, with these differences:

| Step | On your machine | Remote |
| --- | --- | --- |
| Before starting | Preflight | Stop if a PR from a `factory/*` branch is open, or the backlog is empty |
| Jobs | Up to three | One |
| Worktree | `wt switch --create` | `git worktree add -b factory/<job-id> .claude/worktrees/<job-id> origin/main` |
| Backlog | Checked off on `main` | Checked off in the job's branch, so the PR carries it |
| `MERGE` decision | Merges to `main` | Opens a PR |
| Opening a PR | `gh pr create` | `gh api repos/{owner}/{repo}/pulls`, because the cloud's GitHub proxy rejects `gh pr` |
| Dashboard and cleanup | Yes | Neither, the session is temporary |

- It never pushes to `main`, whatever the risk. Nobody is watching the run.
- `ESCALATE` pushes nothing. The run ends with the reason, and the work stays in that cloud session.
- The PR body is `spec.md`, then line 2 of `decision.md` and the result of `make check`. The feature text goes through a file, never a shell command.
- The run ends by printing the job id and the PR link, or why there is none.

You merge the PR with GitHub's button. `/factory approve` does not know the job, because `board.json` is not in Git.

## The scheduled task

Create it at [claude.ai/code/routines](https://claude.ai/code/routines), or with `/schedule` in the CLI.

| Setting | Value |
| --- | --- |
| Name | Factory: next backlog item |
| Repository | `learnwithparam/link-to-bio` |
| Trigger | Weekly, Monday at 09:00 |
| Network access | Limited, with package managers allowed |
| Connectors | None |
| Secrets | None |

Prompt:

```text
Read .claude/skills/factory/SKILL.md and follow it with the input `remote`.
Push only to the new factory/<job-id> branch. Never push to main and never merge.
Finish with the PR link, or one line on why there is no PR.
```

The prompt names the file because `/factory` can only be started by a person typing it, and the docs do not say whether a scheduled prompt counts.

Rust, Bun and `gh` are already in the cloud image, so there is no setup script.

**Try it:** click **Run now** instead of waiting for Monday, then open the run from the task's History.

## Decisions

Change these here before building.

- **Always a PR:** a low-risk job merges itself locally, but only while someone is there to notice a mistake.
- **Schedule, not API:** it needs no token. An API trigger can start the same task later. Its text is untrusted input, so it would need its own review.
- **One open PR at a time:** an unmerged item is still unchecked on `main`, so without this rule the next run would build it again.
- **Protect `main` on GitHub separately:** the cloud proxy does not limit which branches a run can push to, so "never push to main" is only an instruction. A branch rule would enforce it, but it would also affect local `/factory` merges, which push straight to `main`.

## Testing criteria

### Check first, in a cloud session

These are not settled by the docs. If one fails, change this spec before building.

- [ ] R1. `make check` passes. The docs warn that Bun can have trouble fetching packages through the cloud proxy.
- [ ] R2. The factory's agents start, and the builder can be resumed with `SendMessage`.
- [ ] R3. `gh api` can open a PR.

### Files (`bun test` in `factory/`, run by `make check`)

- [ ] R4. The command table in `SKILL.md` lists `/factory remote`, and its remote steps never push to `main`.

### By hand

- [ ] R5. **Run now** with `007-skip-link` in the backlog opens one PR from `factory/007-skip-link`. `main` is unchanged.
- [ ] R6. The PR contains the feature, its test and the checked-off backlog line, and shows the gate result.
- [ ] R7. **Run now** again while that PR is open starts no job.
- [ ] R8. After the PR is merged, a run with an empty backlog opens nothing and says so.

### Done

- [ ] `make check` passes with no warnings.
- [ ] `AGENTS.md` mentions the scheduled task in one line.
- [ ] Every check above passes.
