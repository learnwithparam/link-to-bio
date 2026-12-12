# Spec 04: The .claude folder

One or two small, useful examples for each part of `.claude/`, so a workshop can show what each is for and when to choose it.

Status: draft on 2026-12-12, waiting for approval. Formats come from the [Claude Code docs](https://code.claude.com/docs/en/claude-directory), read on that date.

## Scope

In: rules, skills, commands, agents, agent memory, workflows, output styles, settings, hooks, and the MCP file next to the folder.

Out: plugins, managed settings, `.worktreeinclude` (this repo has no ignored file that a worktree needs), and changes to your home folder.

Every example does a real job in this repo. This spec and the factory do not depend on each other, so either can be built first.

## Which one to use

| You want | Use | When it applies |
| --- | --- | --- |
| Facts Claude always needs | `CLAUDE.md` | Every session |
| Guidance for some files only | `rules/` | When Claude reads or edits a matching file |
| A repeatable task | `skills/` | When you type it, or Claude sees that it fits |
| The older, single-file form of a skill | `commands/` | Same as a skill |
| A specialist with its own context and tools | `agents/` | When you or Claude hand it work |
| Notes a specialist keeps between runs | `agent-memory/` | Each time that agent runs |
| Many agents run by a fixed script | `workflows/` | When you start it |
| A different way of answering | `output-styles/` | Every reply, once selected |
| Something allowed or blocked | Permissions in `settings.json` | Every tool call |
| Something that must always happen | Hooks in `settings.json` | Every matching event |
| A connection to an outside tool | `.mcp.json` | When Claude needs the tool |

The main lesson is **guidance or guarantee**. Claude reads instructions, rules and skills, and can still miss one. Claude Code itself applies permissions and hooks, whatever Claude decides.

## Files

```text
CLAUDE.md                        # exists, imports AGENTS.md
.mcp.json
.claude/
  settings.json
  settings.local.json            # ignored, personal
  hooks/format-rust.sh           # a script that settings.json points to
  rules/web.md
  rules/api.md
  skills/add-link/SKILL.md
  skills/retro/SKILL.md
  commands/check.md
  agents/link-checker.md
  agent-memory/link-checker/     # written by the agent, committed
  workflows/check-links.js
  output-styles/workshop.md
web/tests/claude-folder.test.ts  # make check already runs this folder
```

`.gitignore` gains `.claude/settings.local.json`. Skills, commands and agents are at most 60 lines each.

## The examples

### `CLAUDE.md`: facts Claude always needs

Already here: one line, `@AGENTS.md`, so other coding tools can read the same instructions. It loads in every session, so it stays short.

### `rules/`: guidance for some files only

1. `web.md`, for `web/**`
2. `api.md`, for `api/**`

```markdown
---
paths:
  - "web/**"
---
# Web rules
```

The Web and API sections **move** here from `coding_standard.md`, word for word. That file keeps Both and Security, and points to the two rules. Work on the page then no longer loads Rust guidance. `AGENTS.md` points to the rules too, for tools that do not load them.

**Try it:** ask about `web/src/lib/price.ts`, then run `/context` to see which rules loaded.

### `skills/`: a repeatable task

1. **`add-link`**, which Claude can start by itself. "Add my new workshop to the page" is enough. It covers the steps that are easy to forget:
   1. Open the URL and confirm the title and price. If it cannot be reached, ask instead of guessing.
   2. Update the copy in `spec/01-links.md`, then `api/src/profile.rs`, then `api/tests/fixtures/profile.json`.
   3. Run `make check` and look at the page.
2. **`retro`**, which only a person can start, because it sets `disable-model-invocation: true`. `/retro [job-id]` looks back at one factory job, or at the current session if no id is given.
   1. Find what cost time or went wrong: mistakes a check could have caught, files that were hard to find, rules that were missing or ignored.
   2. Suggest at most three improvements, each with its evidence, the exact change and the file it belongs in.
   3. Prefer an automated check to a written rule. "Nothing worth changing" is a valid result. It edits nothing.

`retro` is adapted from [mattpocock/skills](https://github.com/mattpocock/skills) (MIT) and credits it in the file.

**Try it:** ask for a new link without naming the skill, then run `/retro`.

### `commands/`: the older form of a skill

One file, `check.md`, run as `/check`:

```markdown
---
description: Run the gate and explain any failure.
disable-model-invocation: true
---
Output of `make check`:

!`make check 2>&1 | tail -60`

If it passed, say so in one line. Otherwise name the first real failure, its cause and the smallest fix. Change nothing.
```

The line starting with `!` runs before Claude sees the prompt, so Claude gets the output itself. Skills can do the same. Commands still work, but a skill is the better choice for anything new, so this is the only one.

**Try it:** run `/check`, break a test, and run it again.

### `agents/` and `agent-memory/`: a specialist that remembers

`link-checker` requests each URL it is given and reports which ones work:

```yaml
name: link-checker
description: Checks that links on the page still work. Use before a release or after editing links.
tools: Bash, Read
model: haiku
memory: project
```

- It works in its own context, so pages of request output stay out of the main conversation. The work is simple, so it uses a small model.
- It reports `works`, `broken` or `could not check`. A timeout or a blocked request is `could not check`, never `broken`.
- `memory: project` gives it a folder in the repo for notes, such as how a site answers automated requests. It reads them at the start of each run.
- Memory also gives the agent Write and Edit, even though `tools` does not list them. Its instructions limit it to its own folder.

Commit the memory, but **review it like code**. In a trial run the agent recorded a timeout on maven.com, which may only have been a bad moment. Keep notes about how a site behaves, and delete results from a single run.

**Try it:** "Use link-checker on the social links", read the notes it saved, then run it again.

The factory's agents in [spec 02](02-factory.md) are the second example: several specialists, each with its own tools and model.

### `workflows/`: many agents from a script

`check-links.js`, run as `/check-links`, starts one `link-checker` for each group of links:

```js
export const meta = {
  name: 'check-links',
  description: 'Check every link on the page, one agent per group',
}

const GROUPS = {
  type: 'object',
  required: ['groups'],
  properties: {
    groups: {
      type: 'array',
      items: {
        type: 'object',
        required: ['id', 'urls'],
        properties: {
          id: { type: 'string' },
          urls: { type: 'array', items: { type: 'string' } },
        },
      },
    },
  },
}

const found = await agent(
  'Read api/tests/fixtures/profile.json. Return each group id with its link URLs.',
  { schema: GROUPS },
)
if (!found) return 'Could not read the links.'

const reports = await pipeline(found.groups, (group) =>
  agent(`Check these links. Do not update your memory.\n${group.urls.join('\n')}`, {
    label: group.id,
    agentType: 'link-checker',
  }),
)

return found.groups.map((group, i) => ({
  group: group.id,
  report: reports[i] ?? 'No report: the agent did not finish.',
}))
```

The script decides what runs next, not Claude. The agents leave their memory alone because several run at once and would write to the same file.

Three groups do not need this much machinery. The example is small so that it is easy to read. Use a workflow for real when there are more items than one conversation can handle.

**Try it:** run `/check-links` and watch it in `/workflows`.

### `output-styles/`: a different way of answering

`workshop.md` is for teaching live:

```markdown
---
name: Workshop
description: Short explanations for a live audience
keep-coding-instructions: true
---
Before each change, say in one sentence what you are about to do and why.
After it, name the Claude Code feature that was used, if any, such as a rule, skill or hook.
Use plain words. Keep code samples under 15 lines.
```

It changes how Claude answers, not what it knows about the repo. Subagents do not use it.

**Try it:** restart Claude Code, run `/output-style Workshop`, and ask the same question before and after.

### `settings.json`: what is allowed, and what always happens

1. **Permissions.** `AGENTS.md` asks for Bun. This blocks the other package managers:

   ```json
   "permissions": {
     "allow": ["Bash(make check)"],
     "deny": ["Bash(npm *)", "Bash(npx *)", "Bash(pnpm *)", "Bash(yarn *)"]
   }
   ```

   `allow` works only after you trust the folder. `deny` works either way.

2. **A hook.** After Claude uses Edit or Write on a Rust file, `format-rust.sh` formats it:

   ```json
   "hooks": {
     "PostToolUse": [
       {
         "matcher": "Edit|Write",
         "hooks": [
           { "type": "command", "command": "\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/format-rust.sh" }
         ]
       }
     ]
   }
   ```

   The script reads the edited file's path from the JSON on standard input with `jq`, ignores anything that is not a `.rs` file, and runs `rustfmt --edition 2024` on the rest. If formatting fails, it exits with code 2, which sends the error back to Claude.

`hooks/` is only a place to keep scripts. Claude Code runs nothing in it unless the settings point there.

`settings.local.json` holds the same kind of settings for one person, such as `{ "outputStyle": "Workshop" }`. It is not committed.

**Try it:** ask Claude to run `npm --version`, then to add a badly formatted function to a Rust file.

### `.mcp.json`: an outside tool

This sits next to `.claude/`, not inside it. It connects the public Astro docs, which need no account:

```json
{
  "mcpServers": {
    "astro-docs": { "type": "http", "url": "https://mcp.docs.astro.build/mcp" }
  }
}
```

Each person approves the server before it is used.

**Try it:** ask an Astro question and check that the answer came from the docs tool.

### Your home folder

`~/.claude/` takes most of the same folders and applies them to every project on your machine. Put what the team needs in the repo, and what only you want at home.

## Decisions

Change these here before building.

- **Rules are moved, not copied:** two copies of the coding standard would drift apart.
- **One example where two would repeat the lesson:** commands, workflows, styles and MCP have one each.
- **`link-checker` is used three times:** as an agent, with memory, and in a workflow. Keeping the job the same makes the differences easier to see.

## Testing criteria

### Files (`web/tests/claude-folder.test.ts`)

- [ ] C1. Every committed file listed above exists, except the agent memory, and its frontmatter or JSON parses.
- [ ] C2. Each rule's `paths` matches at least one tracked file, and `coding_standard.md` has no Web or API section.
- [ ] C3. Every hook command in `settings.json` points to a file that exists and is executable.
- [ ] C4. `format-rust.sh` formats a messy Rust file, leaves other files alone, and exits 2 on a syntax error.
- [ ] C5. Git ignores `settings.local.json` and no other file listed above.

### By hand, in a fresh session

- [ ] C6. Reading a file in `web/` loads `web.md` and not `api.md`.
- [ ] C7. Asking for a new link starts `add-link` without naming it. `/retro` runs only when typed, and changes no files.
- [ ] C8. `/check` reports a pass, and explains a test broken on purpose.
- [ ] C9. `npm --version` is refused.
- [ ] C10. `link-checker` saves a note and uses it on the next run.
- [ ] C11. `/check-links` returns one report per group.
- [ ] C12. The Workshop style changes the replies, and Default restores them.
- [ ] C13. An Astro question is answered through `astro-docs`.

### Done

- [ ] `make check` passes with no warnings and includes C1 to C5.
- [ ] `AGENTS.md` points to `.claude/rules/`.
- [ ] Every check above passes.
