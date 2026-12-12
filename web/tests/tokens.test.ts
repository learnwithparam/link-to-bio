import { expect, test } from "bun:test";
import { Glob } from "bun";

const root = new URL("../..", import.meta.url).pathname;
const read = (path: string) => Bun.file(root + path).text();

test("tokens.css holds every CSS token in design.md", async () => {
  const tokens = await read("web/src/styles/tokens.css");
  const declared = [
    ...(await read("design.md")).matchAll(/^\s+(--[\w-]+: .+?;)/gm),
  ].map((match) => match[1] ?? "");
  expect(declared.length).toBeGreaterThan(30);
  expect(declared.filter((token) => !tokens.includes(token))).toEqual([]);
});

test("components use tokens, never raw values", async () => {
  const files = [...new Glob("**/*.astro").scanSync(`${root}web/src`)];
  expect(files.length).toBeGreaterThan(0);
  for (const file of files) {
    const source = await read(`web/src/${file}`);
    const styles = source.match(/<style[\s\S]*?<\/style>/g)?.join("") ?? "";
    const raw = styles.match(/#[\da-f]{3,8}\b|\b[\d.]+(px|r?em|m?s)\b|rgba?\(/gi);
    expect({ file, raw }).toEqual({ file, raw: null });
  }
});

test("favicon C3 is square and uses only the forest and lime tokens", async () => {
  const svg = await read("web/public/favicon.svg");
  const [, width, height] =
    svg.match(/viewBox="0 0 ([\d.]+) ([\d.]+)"/) ?? [];
  expect(width).toBeDefined();
  expect(width).toBe(height);

  const design = await read("design.md");
  const token = (name: string) =>
    design.match(new RegExp(`--color-${name}: (#[\\dA-F]{6});`))?.[1] ?? name;
  const paints = [...svg.matchAll(/\b(?:fill|stroke)="([^"]*)"/g)].map(
    (match) => match[1] ?? "",
  );
  expect([...new Set(paints)].sort()).toEqual(
    [token("forest"), token("lime"), "none"].sort(),
  );
  // Without a root fill, SVG paints shapes black.
  expect(svg).toMatch(/<svg[^>]* fill="none"/);
  // No other way to set a color.
  expect(svg).not.toMatch(/style|color|rgb|hsl/i);
});

test("favicon C4 holds only plain shapes and no external reference", async () => {
  const svg = await read("web/public/favicon.svg");
  const tags = [...svg.matchAll(/<([a-z][\w:-]*)/gi)].map((match) => match[1]);
  expect([...new Set(tags)].sort()).toEqual(["g", "path", "rect", "svg"]);
  const body = svg.replace('xmlns="http://www.w3.org/2000/svg"', "");
  expect(body).not.toMatch(/href|src|url\(|\/\/|<!DOCTYPE|<\?/i);
});
