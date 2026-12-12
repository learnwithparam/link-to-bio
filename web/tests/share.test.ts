import { expect, test } from "bun:test";
import { profileUrl, qrCode, shareLinks } from "../src/lib/share";

const url = "https://links.example/learnwithparam";

const read = (href: string) => {
  const { protocol, host, pathname, searchParams } = new URL(href);
  return {
    address: `${protocol}${host && `//${host}`}${pathname}`,
    params: [...searchParams],
  };
};

// C4: the second name breaks any URL that is not fully encoded.
test.each(["Param Harrison", "A&text=b #1? \"q\" 'q' +1 50%\nZoë 日本 🎉"])(
  "C3 C4 builds the four share URLs for %j",
  (name) => {
    const links = shareLinks(url, name);
    expect(read(links.x)).toEqual({
      address: "https://x.com/intent/tweet",
      params: [
        ["url", url],
        ["text", name],
      ],
    });
    expect(read(links.linkedin)).toEqual({
      address: "https://www.linkedin.com/sharing/share-offsite/",
      params: [["url", url]],
    });
    expect(read(links.whatsapp)).toEqual({
      address: "https://wa.me/",
      params: [["text", `${name} ${url}`]],
    });
    expect(read(links.email)).toEqual({
      address: "mailto:",
      params: [
        ["subject", name],
        ["body", `${name} ${url}`],
      ],
    });
    for (const link of Object.values(links)) expect(link).not.toContain("+");
  },
);

test("C3 encodes spaces in the email as %20", () => {
  expect(shareLinks(url, "Param Harrison").email).toStartWith(
    "mailto:?subject=Param%20Harrison&body=Param%20Harrison%20https",
  );
});

test("C5 drops the query string and hash", () => {
  expect(profileUrl(`${url}?utm_source=x&a=b#top`)).toBe(url);
  expect(profileUrl("http://127.0.0.1:8082/learnwithparam")).toBe(
    "http://127.0.0.1:8082/learnwithparam",
  );
});

test("C13 leaves a quiet zone of exactly 4 modules", () => {
  const { size, path } = qrCode(url);
  const modules = [...path.matchAll(/M(\d+) (\d+)h1v1h-1z/g)];
  for (const axis of [1, 2]) {
    const positions = modules.map((module) => Number(module[axis]));
    expect(Math.min(...positions)).toBe(4);
    expect(Math.max(...positions)).toBe(size - 5);
  }
});
