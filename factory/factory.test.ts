import { expect, test } from "bun:test";
import { Glob } from "bun";

// Keeps the skill, the agents, the dashboard and design.md consistent.
const root = new URL("..", import.meta.url).pathname;
const read = (path: string) => Bun.file(root + path).text();

const REVIEW_TOOLS = "Read, Grep, Glob, Bash, Write";
const AGENTS: Record<string, { model: string; tools: string }> = {
  "spec-writer": { model: "opus", tools: "Read, Grep, Glob, Write" },
  builder: { model: "inherit", tools: "Read, Grep, Glob, Bash, Edit, Write" },
  "review-security": { model: "opus", tools: REVIEW_TOOLS },
  "review-ux": { model: "sonnet", tools: REVIEW_TOOLS },
  "review-ui": { model: "sonnet", tools: REVIEW_TOOLS },
  "review-code": { model: "sonnet", tools: REVIEW_TOOLS },
  approver: { model: "inherit", tools: REVIEW_TOOLS },
};
const STAGES = ["queued", "spec", "build", "review", "approver", "merged", "pr-open", "needs-human"];

const SKILL = ".claude/skills/factory/SKILL.md";

// The only JSON block in a file that holds a job.
async function jobExample(path: string) {
  const block = (await read(path)).match(/```json\n([\s\S]*?)```/)?.[1] ?? "";
  const parsed = JSON.parse(block);
  return parsed.jobs?.[0] ?? parsed;
}

function frontmatter(source: string): Record<string, string> {
  const block = source.match(/^---\n([\s\S]*?)\n---\n/)?.[1] ?? "";
  return Object.fromEntries(
    block.split("\n").map((line) => {
      const colon = line.indexOf(":");
      return [line.slice(0, colon), line.slice(colon + 1).trim()];
    }),
  );
}

test("F1 the seven agents match the table in spec 02", async () => {
  const files = [...new Glob("*.md").scanSync(`${root}.claude/agents`)];
  expect(files.sort()).toEqual(Object.keys(AGENTS).map((name) => `${name}.md`).sort());
  for (const [name, expected] of Object.entries(AGENTS)) {
    const fields = frontmatter(await read(`.claude/agents/${name}.md`));
    expect(fields).toEqual({ name, description: expect.any(String), ...expected });
    expect(fields.description).not.toBe("");
  }
});

test("F2 SKILL.md is person-only and names every agent, stage and command", async () => {
  const skill = await read(SKILL);
  expect(frontmatter(skill)["disable-model-invocation"]).toBe("true");
  expect(frontmatter(skill)["argument-hint"]).toContain("| all |");
  const names = [
    ...[...Object.keys(AGENTS), ...STAGES].map((name) => `\`${name}\``),
    "`/factory <feature>`",
    "`/factory next`",
    "`/factory all`",
    "`/factory approve <job-id>`",
    "`/factory rework <job-id> <note>`",
  ];
  expect(names.filter((name) => !skill.includes(name))).toEqual([]);
});

test("F3 job state is ignored and factory files are not", () => {
  // --no-index also reports a tracked file that matches an ignore rule.
  const ignored = (path: string) =>
    Bun.spawnSync(["git", "check-ignore", "-q", "--no-index", path], { cwd: root }).exitCode;
  for (const path of ["factory/board.json", "factory/jobs/x/spec.md", ".claude/worktrees/x"]) {
    expect({ path, exit: ignored(path) }).toEqual({ path, exit: 0 });
  }
  const tracked = [
    "factory/dashboard.html",
    "factory/backlog.md",
    ".claude/skills/factory/SKILL.md",
    ...Object.keys(AGENTS).map((name) => `.claude/agents/${name}.md`),
  ];
  for (const path of tracked) {
    expect({ path, exit: ignored(path) }).toEqual({ path, exit: 1 });
  }
});

test("F4 the dashboard is self-contained, inserts only text and uses design.md colors", async () => {
  const html = await read("factory/dashboard.html");
  // No "//" at all rules out every absolute and protocol-relative URL.
  expect(html).not.toContain("//");
  expect(html).not.toMatch(/innerHTML|outerHTML|insertAdjacentHTML|document\.write/);

  const design = await read("design.md");
  const tokens = html.match(/:root \{[\s\S]*?\n  \}/)?.[0] ?? "";
  const colors = [...tokens.matchAll(/--color-[\w-]+: [^;]+;/g)].map(([color]) => color);
  expect(colors.length).toBeGreaterThan(5);
  expect(colors.filter((color) => !design.includes(color))).toEqual([]);

  const raw = /#[\da-f]{3,8}\b|\b(?:rgb|hsl)a?\(/gi;
  expect(html.match(raw)).toHaveLength(colors.length);
});

test("the dashboard has one URL in the Makefile, AGENTS.md and SKILL.md", async () => {
  const makefile = await read("Makefile");
  const port = makefile.match(/http\.server (\d+) --bind 127\.0\.0\.1/)?.[1];
  expect(port).toBeDefined();
  for (const path of ["Makefile", "AGENTS.md", ".claude/skills/factory/SKILL.md"]) {
    const urls = (await read(path)).match(/http:\/\/[\w.:]+\/dashboard\.html/g);
    expect({ path, urls }).toEqual({ path, urls: [`http://127.0.0.1:${port}/dashboard.html`] });
  }
});

test("the dashboard has a column and a readable name for every stage", async () => {
  const html = await read("factory/dashboard.html");
  const names = JSON.parse(html.match(/const STAGES = (\{[\s\S]*?\});/)?.[1] ?? "{}");
  expect(Object.keys(names)).toEqual(STAGES);
  expect(Object.values(names)).toEqual(
    ["Queued", "Spec", "Build", "Review", "Decision", "Merged", "PR open", "Needs you"],
  );
});

test("the job examples in SKILL.md and spec 02 have the same fields", async () => {
  const job = await jobExample(SKILL);
  expect(job.feature).toEqual(expect.any(String));
  expect(job.stage_at).toMatch(/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
  expect(STAGES).toContain(job.stage);
  expect(Object.keys(await jobExample("spec/02-factory.md"))).toEqual(Object.keys(job));
});

test("SKILL.md states the limit on running jobs once", async () => {
  const skill = await read(SKILL);
  expect(skill.match(/\bthree\b/gi)).toHaveLength(1);
  expect(skill).toContain("At most three jobs run at once.");
  expect(skill).not.toMatch(/one job at a time/i);
});

test("R4 the command table lists /factory remote and its steps never push to main", async () => {
  const skill = await read(SKILL);
  expect(frontmatter(skill)["argument-hint"]).toContain("| remote |");
  const table = skill.match(/## Commands\n([\s\S]*?)\n## /)?.[1] ?? "";
  expect(table).toContain("| `/factory remote` |");

  const remote = skill.match(/\n## Remote\n([\s\S]*?)(?=\n## )/)?.[1] ?? "";
  expect(remote).toContain("Never push to `main`");
  const pushes = remote.match(/git push[^\n`]*/g) ?? [];
  expect(pushes).toEqual(["git push -u origin factory/<job-id>"]);
  expect(remote).not.toMatch(/origin main|--force|merge --no-ff/);
});
