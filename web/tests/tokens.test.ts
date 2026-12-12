import { expect, test } from "bun:test";
import { Glob } from "bun";
import fixture from "../../api/tests/fixtures/profile.json";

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

test.skipIf(fixture.avatar_url === null)("avatar C6 the photo is a small square JPEG with no metadata", async () => {
  const bytes = await Bun.file(`${root}web/public${fixture.avatar_url}`).bytes();
  expect(bytes.length).toBeLessThanOrEqual(100 * 1024);

  // Walk the segments up to the image data. Each is 0xFF, a marker, then a length.
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  expect(view.getUint16(0)).toBe(0xffd8);
  let size: number[] = [];
  const metadata: string[] = [];
  for (let at = 2; view.getUint8(at + 1) !== 0xda; at += 2 + view.getUint16(at + 2)) {
    expect(view.getUint8(at)).toBe(0xff);
    const marker = view.getUint8(at + 1);
    // SOF0 to SOF2 hold the size.
    if (marker >= 0xc0 && marker <= 0xc2) {
      size = [view.getUint16(at + 7), view.getUint16(at + 5)];
    }
    // APP1 to APP15 and comments hold EXIF, GPS, XMP and IPTC. APP0 is the JFIF header.
    if ((marker > 0xe0 && marker <= 0xef) || marker === 0xfe) {
      metadata.push(marker.toString(16));
    }
  }
  expect(metadata).toEqual([]);
  const [width = 0, height] = size;
  expect(width).toBe(height ?? NaN);
  expect(width).toBeGreaterThanOrEqual(256);
  expect(width).toBeLessThanOrEqual(512);
});

test("avatar C7 the default is square plain shapes in design.md colors", async () => {
  const svg = await read("web/public/avatars/default.svg");
  const [, width, height] = svg.match(/viewBox="0 0 ([\d.]+) ([\d.]+)"/) ?? [];
  expect(width).toBeDefined();
  expect(width).toBe(height);

  const palette = [
    ...(await read("design.md")).matchAll(/--color-\w+: (#[\dA-F]{6});/g),
  ].map((match) => match[1] ?? "");
  const paints = [...svg.matchAll(/\b(?:fill|stroke)="([^"]*)"/g)].map(
    (match) => match[1] ?? "",
  );
  expect(paints.length).toBeGreaterThan(1);
  expect(paints.filter((paint) => ![...palette, "none"].includes(paint))).toEqual([]);
  // Without a root fill, SVG paints shapes black.
  expect(svg).toMatch(/<svg[^>]* fill="none"/);
  expect(svg).not.toMatch(/style|color|rgb|hsl/i);

  const tags = [...svg.matchAll(/<([a-z][\w:-]*)/gi)].map((match) => match[1]);
  expect([...new Set(tags)].sort()).toEqual(["circle", "path", "rect", "svg"]);
  const body = svg.replace('xmlns="http://www.w3.org/2000/svg"', "");
  expect(body).not.toMatch(/href|src|url\(|\/\/|<!DOCTYPE|<\?/i);
});

test("avatar C8 is styled by tokens, with its size matching the img attributes", async () => {
  const page = await read("web/src/pages/[username].astro");
  const rule = page.match(/\.avatar \{[^}]*\}/)?.[0] ?? "";
  for (const declaration of [
    "width: var(--avatar-size);",
    "height: var(--avatar-size);",
    "border-radius: var(--radius-pill);",
    "box-shadow: var(--shadow-soft);",
    "object-fit: cover;",
  ]) {
    expect(rule).toContain(declaration);
  }
  const size = (await read("web/src/styles/tokens.css")).match(
    /--avatar-size: (\d+)px;/,
  )?.[1];
  expect(size).toBeDefined();
  const img = page.match(/<img[\s\S]*?\/>/)?.[0] ?? "";
  expect(img).toContain(`width="${size}"`);
  expect(img).toContain(`height="${size}"`);
});
