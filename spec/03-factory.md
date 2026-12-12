# Spec 03: Factory upgrades

Adds a plan with a stop for human decisions, a PR with evidence for every job, and a record of why things were decided.

Status: draft on 2026-12-12, waiting for approval. Build [spec 02](02-factory.md) first. Where the two disagree, this one wins.

## Scope

In: a planner, acceptance criteria for risks, a PR template with screenshots, a blast radius check, a decision log and ADRs.

Out: skills, rules and commands the loop does not need, including `/retro` ([spec 04](04-claude-folder.md)), packaging the factory for other repos, hosted CI, screenshots in the dashboard, video.

## The loop

This diagram replaces the one in `SKILL.md`.

```text
                   ┌──────────────────┐
                   │     feature      │
                   └─────────┬────────┘
                             ▼
                   ┌──────────────────┐
                   │   spec-writer    │
                   │       opus       │
                   └─────────┬────────┘
                             ▼
                   ┌──────────────────┐   ASK   ┌─────────────┐
                   │     planner      ├────────►│ needs-human │
                   │       opus       │◄────────┤             │
                   └─────────┬────────┘ /factory└─────────────┘
                             ▼ AUTO      answer
                   ┌──────────────────┐
                   │     builder      │◄────────────────────┐
                   │  (own worktree)  │                     │
                   └─────────┬────────┘                     │
        ┌─────────────┬──────┴──────┬─────────────┐         │
        ▼             ▼             ▼             ▼         │
  ┌───────────┐ ┌───────────┐ ┌───────────┐ ┌───────────┐   │
  │  security │ │     ux    │ │ ui design │ │    code   │   │
  │    opus   │ │   sonnet  │ │   sonnet  │ │   sonnet  │   │
  └─────┬─────┘ └─────┬─────┘ └─────┬─────┘ └─────┬─────┘   │
        └─────────────┴──────┬──────┴─────────────┘         │
                             ▼                              │
                   ┌──────────────────┐   any CHANGES:      │
                   │   WAIT FOR ALL   ├─────────────────────┘
                   │   4 reviews in   │   resume builder
                   └─────────┬────────┘   (max 2 rounds)
                             ▼ all PASS (or max rounds hit)
                   ┌──────────────────┐
                   │     approver     │
                   │  (blast radius)  │
                   └─────────┬────────┘
                             ▼
                   ┌──────────────────┐
                   │ PR with evidence │
                   └─┬───────┬───────┬┘
            LOW RISK │       │ MED   │ HIGH RISK
                     ▼       ▼       ▼
            ┌─────────────┐ ┌────┐ ┌─────────────┐
            │ auto-merge  │ │wait│ │  draft PR,  │ ◄── /factory approve
            │   to main   │ │    │ │ needs-human │
            └─────────────┘ └────┘ └─────────────┘
```

## Files

New or changed since spec 02:

```text
.claude/
  agents/planner.md              # new, the eighth agent
  skills/
    blast-radius/SKILL.md        # used by the approver
    decision-log/SKILL.md        # used by the planner, builder and approver
    adr/SKILL.md                 # used by the planner and builder
    pr/SKILL.md                  # used by the approver
.github/pull_request_template.md # the one copy of the PR layout
docs/adr/NNNN-slug.md            # created with the first ADR
factory/jobs/<job-id>/           # ignored, as before
  plan.md
  answers.md                     # only if the planner asked something
  decisions.tsv
  pr.md
  shots/before-<screen>-<width>.png
  shots/after-<screen>-<width>.png
```

Agents load their skills through the `skills` field in their frontmatter, such as `skills: adr, decision-log`. The four skills must not set `disable-model-invocation`, because Claude Code cannot preload a skill that does.

Each skill is one file of at most 60 lines, written for this repo, with a line crediting its source:

| Skill | Adapted from |
| --- | --- |
| `pr`, `adr` | [mattpocock/skills](https://github.com/mattpocock/skills) (MIT) |
| `blast-radius`, `decision-log` | [pstack-claude](https://github.com/michael-denyer/pstack-claude) (MIT), where the log is called `show-me-your-work` |

### `factory/board.json`

- `stage` gains `plan`, between `spec` and `build`. The dashboard gains a Plan column.
- A `needs-human` job with `builder: null` is waiting for an answer. With a builder, it is waiting for approval.
- `pr_url` is set for every job that opened a PR, whatever its risk.

The dashboard's job panel also shows `plan.md`, `answers.md`, `decisions.tsv` and `pr.md` as plain text.

## Plan

The spec says what to build. The plan says how, what could go wrong, and whether a person has to decide anything first. Most plans continue without stopping.

| File | Model | Tools | Writes |
| --- | --- | --- | --- |
| `planner` | `opus` | Read, Grep, Glob, Bash, Write | `plan.md`, rows in `decisions.tsv` |

It reads `spec.md`, `answers.md` if there is one, `docs/adr/`, and the code the feature touches. It writes `plan.md`:

```markdown
PLAN: AUTO | ASK
RISK: low | medium | high

## Steps
1. One small change, and the files it touches.

## Risk criteria
- [ ] R1. Risk: what could go wrong. Accepted when: something a test or command can check.

## Screens
- home: /learnwithparam

## ADR
None, or the title of the decision to record.

## Questions
1. The question, the options, and which one the planner recommends.
```

- The planner can raise the spec's risk but never lower it. The orchestrator copies the result to the board.
- Every risk needs a criterion. If nothing can check it, the plan says so, and the job is at least medium risk.
- `Screens` lists every page or state the change affects visually. It says `None` when there are none.

### When it asks

`ASK` needs at least one question, and only for these:

- A product choice the spec leaves open, where the options differ for users.
- Something hard to undo: deleting or migrating data, or breaking a public API or URL.
- Auth, billing, secrets, or a new paid service.
- A conflict with the spec or an existing ADR.

For anything else, the planner takes the smallest reasonable option and logs it. High risk alone is not a reason to ask, because the approver still stops a high-risk job before it merges.

On `ASK`, the job moves to `needs-human` with the first question as its `reason`. No worktree exists yet and nothing is pushed. The orchestrator prints every question.

`/factory answer <job-id> <text>` adds the text to `answers.md`, runs the planner again and carries on. It works only on a job that is waiting for an answer. On such a job, `approve` and `rework` change nothing and point to `answer`. An answer settles the question. It does not approve the merge.

## Decision log

`decisions.tsv` has one row per real choice, so a person can check an unattended run without reading the conversation.

```text
who	what	why	evidence	result
planner	Keep links in the JSON file	No editing in scope	spec.md Scope	open
builder	Reuse LinkCard	Same markup and states	web/src/components/LinkCard.astro	tests pass
```

- Log a choice between real options, a change of approach, or something abandoned. Routine steps stay out.
- `evidence` points to a file, a command or a commit.
- Rows are only ever added. To correct one, add a row that says which it replaces.
- The planner, builder and approver write to it, and they never run at the same time. Reviewers do not.

## ADRs

An ADR records why a decision was made, for someone reading the code later. Write one only when all three are true:

1. It is hard to reverse.
2. It would surprise someone who lacks the context.
3. There were real alternatives.

Most jobs have none. The planner names it, and the builder writes `docs/adr/NNNN-slug.md` on the job's branch, so it is reviewed and merged with the code:

```markdown
# Short title of the decision

One to three sentences: the context, what we decided, and why.
```

Add `Considered options` or `Consequences` only when they help. `NNNN` is one more than the highest number in the folder. When a decision changes, write a new ADR that explains what changed and delete the old one. Git keeps it. The code reviewer checks that the ADR matches the code.

## Screenshots

For every entry in `Screens`, at 320 and 1280px wide:

- **Before:** the builder takes these before changing any code, while its worktree still matches `main`. A new page has none.
- **After:** the ui reviewer takes these each round, replacing the last set.

```bash
bunx playwright@1.55.0 screenshot --channel=chrome --full-page --viewport-size=320,800 "http://127.0.0.1:$PAGE/learnwithparam" shots/after-home-320.png
```

This uses the Chrome already on the machine, so it adds no dependency to the repo and downloads no browser. The builder builds the app first, then uses its own ports, `builder-page-` and `builder-api-`, in the same way as [spec 02](02-factory.md#ports).

A state this command cannot reach, such as an open menu, is described in words in the review. Screenshots show only the local app and its test data, because they become public.

### Where they live

`gh` takes the PR body as text, so the images need a URL. The orchestrator commits them to a branch called `factory-evidence`, under `<job-id>/`. That branch shares no history with `main`, so images never reach `main`. It has its own worktree:

```bash
git worktree add --orphan -b factory-evidence .claude/worktrees/factory-evidence
```

If the branch already exists on `origin`, check that out instead. After pushing it, the orchestrator replaces each `shots/<file>` in `pr.md` with `https://github.com/<owner>/<repo>/blob/<commit>/<job-id>/<file>?raw=true`. Using the commit keeps old PRs correct when a later round replaces the images.

## Blast radius

Before deciding, the approver looks for what the change could break outside the diff:

1. Find the one fact that makes the change safe, such as "nothing else reads this field".
2. Look where a text search stops: the API's JSON, shared fixtures, styles, config, and the other half of the app.
3. Prove the fact by running real code, and keep the command and its output.

`decision.md` gains this section, after the reason on line 2:

```markdown
## Blast radius
Safe because: the one fact.
Proof: PROVEN | UNPROVEN, then the command and its result.
Door: two-way | one-way
Could break: each risk, where, and how likely.
```

The approver also checks every criterion in the spec (`C1`) and the plan (`R1`). These rules add to the risk table in spec 02:

| Finding | Risk is at least |
| --- | --- |
| Safety fact `UNPROVEN` | medium |
| A risk criterion is not met | high |
| One-way door | high |

## Pull requests

Every job that reaches the approver gets a PR, except one whose final security review is `CHANGES`. That one stays local, because pushing it would publish the problem.

The approver writes `pr.md` from `.github/pull_request_template.md`. People use the same template for their own PRs.

```markdown
## Summary
What changed and why, in one to three sentences. Add a small diagram, tree or diff if it helps.

## Acceptance criteria
| Criterion | Met | Proof |
| --- | --- | --- |

## Evidence
`make check`: the result.

| Screen | Before | After |
| --- | --- | --- |

## Reviews
| Reviewer | Verdict | What it found |
| --- | --- | --- |

## Merge danger
**Door:** two-way or one-way
**Blast radius:** what it could affect
**Safe because:** the fact, and how it was proven

## Decisions
Answers from a person, ADRs, and the decision log.
```

- A section that does not apply says `None`. It is never deleted.
- Reviews cover every round, so a problem found in round 1 and fixed in round 2 is visible.
- The ux and ui rows say what was checked as well as the verdict.

### Shipping

This replaces the `PR` and `Escalate` steps in spec 02. The merge steps stay, with one change to step 5 below.

| Decision | PR | Then |
| --- | --- | --- |
| `MERGE` | Open it | Run the merge steps straight away, ending at `merged` |
| `PR` | Open it | Stage `pr-open`, and wait for a person |
| `ESCALATE` | Open it as a draft | Stage `needs-human` with the reason, and wait for a person |

- Push the evidence branch, then the job branch, then run `gh pr create --body-file` with `pr.md`. A rework updates the same PR with `gh pr edit --body-file`.
- `/factory approve` on a draft runs `gh pr ready` first.
- Merging still happens locally, so `make check` runs on the exact result before `main` changes. GitHub marks the PR merged once its commits are on `main`.
- In merge step 5, delete the remote branch only after `gh pr view` reports `MERGED`. Deleting it sooner would close the PR as unmerged.
- A person may also use GitHub's merge button. Every `/factory` command therefore starts by checking open PRs. If one was merged, it updates local `main`, cleans up the worktree and sets `merged`. If one was closed, it sets `needs-human` with the reason "PR closed on GitHub".

## Decisions

Change these here before building.

- **The planner is separate from the spec-writer:** what to build and how to build it are checked by different agents, and only the plan can stop the job early.
- **High-risk jobs get a draft PR:** spec 02 pushed nothing for them. A PR gives the person deciding the same evidence as any other job.
- **Failed security reviews stay local:** this is the one exception to a PR for every job.
- **Skills are short rewrites:** installing the originals would bring in many skills the factory does not use.
- **Screenshots are public and permanent:** they sit on a public branch, and nothing deletes old ones.

## Testing criteria

Spec 02's criteria still apply, with eight agents and eight stages. L1 to L3 are replaced by P1 to P3.

### Files (`bun test` in `factory/`, run by `make check`)

- [ ] F5. `planner.md` exists, and every skill an agent lists exists and can be preloaded.
- [ ] F6. Each of the four skills is at most 60 lines, credits its source, and does not set `disable-model-invocation`.
- [ ] F7. The PR template has the six sections above, in order.
- [ ] F8. ADR filenames match `NNNN-slug.md`, and no number is used twice.

### Plan

- [ ] A1. A clear, low-risk feature goes from spec to merge without stopping.
- [ ] A2. A feature with an open product choice stops before any worktree exists, and prints its questions with a recommendation.
- [ ] A3. `/factory answer` continues that job, and the new plan follows the answer.
- [ ] A4. `approve` and `rework` on a job waiting for an answer change nothing.

### Pull requests

- [ ] P1. A low-risk job opens a PR and merges itself. GitHub shows the PR as merged, and its worktree and branches are gone.
- [ ] P2. A medium-risk job reaches `pr-open`, and `main` is unchanged.
- [ ] P3. A high-risk job reaches `needs-human` with a draft PR, and `main` is unchanged.
- [ ] P4. A job with a failed final security review pushes nothing.
- [ ] P5. A UI change shows before and after images at both widths on GitHub, and `main` contains no image from the job.
- [ ] P6. A PR merged with GitHub's button shows as `merged` after the next `/factory` command.
- [ ] P7. A rework updates the same PR, with new images.

### Records

- [ ] E1. Every row in a finished job's `decisions.tsv` points to evidence that exists.
- [ ] E2. A change with an unproven safety fact does not merge itself.
- [ ] E3. A job that qualifies for an ADR merges with one, and a copy change has none.

### Done

- [ ] `make check` passes with no warnings and runs the new file tests.
- [ ] `AGENTS.md` mentions `docs/adr/` and the PR template.
- [ ] Every check above passes.
