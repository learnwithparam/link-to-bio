import { afterAll, beforeAll, expect, test } from "bun:test";
import { Glob } from "bun";
import analytics from "../../api/tests/fixtures/analytics.json";
import fixture from "../../api/tests/fixtures/profile.json";

// Builds the site and runs the real server against a stub API.
const webDir = new URL("..", import.meta.url).pathname;
let respond: (request: Request) => Response;
const api = Bun.serve({ port: 0, fetch: (request) => respond(request) });
let server: Bun.Subprocess | undefined;
let origin = "";

async function freePort(): Promise<number> {
  const probe = Bun.serve({ port: 0, fetch: () => new Response() });
  const { port } = probe;
  await probe.stop(true);
  if (port === undefined) throw new Error("no free port");
  return port;
}

beforeAll(async () => {
  const build = Bun.spawnSync(["bun", "run", "build"], { cwd: webDir });
  if (!build.success) throw new Error(build.stderr.toString());

  const port = await freePort();
  origin = `http://127.0.0.1:${port}`;
  respond = () => Response.json(fixture);
  server = Bun.spawn(["bun", "run", "start"], {
    cwd: webDir,
    env: {
      ...process.env,
      HOST: "127.0.0.1",
      PORT: String(port),
      API_URL: api.url.href,
    },
    stdout: "ignore",
    stderr: "ignore",
  });
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await fetch(origin).catch(() => null)) return;
    await Bun.sleep(50);
  }
  throw new Error("web server did not start");
}, 60_000);

afterAll(async () => {
  server?.kill();
  await server?.exited;
  await api.stop(true);
});

async function load(handler: () => Response) {
  respond = handler;
  const response = await fetch(`${origin}/learnwithparam`);
  return { status: response.status, html: await response.text() };
}

async function select(html: string, selector: string) {
  const found: { attrs: Record<string, string>; text: string }[] = [];
  await new HTMLRewriter()
    .on(selector, {
      element(element) {
        found.push({ attrs: Object.fromEntries(element.attributes), text: "" });
      },
      text(chunk) {
        const last = found.at(-1);
        if (last) last.text += chunk.text;
      },
    })
    .transform(new Response(html))
    .text();
  return found;
}

test("W4 renders the 9 links in order with href and rel", async () => {
  const { status, html } = await load(() => Response.json(fixture));
  expect(status).toBe(200);

  const links = await select(html, "main section a");
  const expected = fixture.groups.flatMap<{ url: string }>((group) => group.links);
  expect(expected).toHaveLength(9);
  expect(links.map((link) => link.attrs.href)).toEqual(
    expected.map((link) => link.url),
  );
  for (const { attrs } of links) {
    expect(attrs.rel).toBe("noopener noreferrer nofollow ugc");
    expect(attrs.target).toBeUndefined();
  }
});

test("renders prices and descriptions only where they exist", async () => {
  const { html } = await load(() => Response.json(fixture));
  const prices = await select(html, "main .price");
  expect(prices.map((price) => price.text)).toEqual([
    "$1,350",
    "$350",
    "$350",
    "$350",
  ]);
  expect(await select(html, "main a p")).toHaveLength(4);
});

test("sets the title and meta description", async () => {
  const { html } = await load(() => Response.json(fixture));
  expect((await select(html, "title"))[0]?.text).toBe("Param Harrison | Links");
  const [meta] = await select(html, 'meta[name="description"]');
  expect(meta?.attrs.content).toBe(fixture.bio);
});

test("C1 renders one Share button before the name, hidden until the script runs", async () => {
  const { html } = await load(() => Response.json(fixture));
  const elements = await select(html, "main h1, main button");
  expect(elements[0]?.text).toBe("Share");
  expect(elements[0]?.attrs).toMatchObject({ type: "button", hidden: "" });
  expect(elements.at(-1)?.text).toBe("Param Harrison");
  expect(elements.filter(({ text }) => text === "Share")).toHaveLength(1);
});

test("C2 renders one labelled dialog with its controls in order", async () => {
  const { html } = await load(() => Response.json(fixture));
  const dialogs = await select(html, "dialog");
  expect(dialogs).toHaveLength(1);
  expect(dialogs[0]?.attrs["aria-labelledby"]).toBe("share-title");
  expect((await select(html, "dialog #share-title"))[0]?.text).toBe(
    "Share this page",
  );
  const controls = await select(html, "dialog button, dialog a");
  expect(controls.map(({ text }) => text.trim())).toEqual([
    "Close",
    "Copy link",
    "X",
    "LinkedIn",
    "WhatsApp",
    "Email",
  ]);
});

test("C12 opens the networks in a new tab and email in place", async () => {
  const { html } = await load(() => Response.json(fixture));
  const links = await select(html, "dialog a");
  const newTab = ["_blank", "noopener noreferrer"];
  expect<unknown>(links.map(({ attrs }) => [attrs.target, attrs.rel])).toEqual([
    newTab,
    newTab,
    newTab,
    [undefined, undefined],
  ]);
});

test("C17 ships only the share and click scripts", async () => {
  const { html } = await load(() => Response.json(fixture));
  const scripts = await select(html, "script");
  const sources = await Promise.all(
    scripts.map(async ({ attrs, text }) =>
      attrs.src ? (await fetch(new URL(attrs.src, origin))).text() : text,
    ),
  );
  expect(sources).toHaveLength(2);
  for (const marker of ["#share-dialog", "/api/click"]) {
    expect(sources.filter((source) => source.includes(marker))).toHaveLength(1);
  }
});

test("C17 C18 marks the 9 profile links, and only those, for the click script", async () => {
  const { html } = await load(() => Response.json(fixture));
  const links = await select(html, "a[data-link-id]");
  expect<unknown>(links.map(({ attrs }) => attrs["data-link-id"])).toEqual(
    fixture.groups.flatMap<{ id: string }>((group) => group.links).map(({ id }) => id),
  );
  expect(await select(html, "dialog a[data-link-id]")).toEqual([]);
});

test.each([404, 500])(
  "C1 C7 an API %d renders no share control and no script",
  async (status) => {
    const { html } = await load(() => Response.json({}, { status }));
    expect(await select(html, "h1")).toHaveLength(1);
    expect(await select(html, "button, dialog, script")).toEqual([]);
  },
);

function withEmbed(title: string) {
  const embed = {
    id: "intro-video",
    title,
    description: null,
    price_usd: null,
    url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
    embed_url: "https://www.youtube-nocookie.com/embed/aqz-KE-bpKQ",
  };
  const [first, ...rest] = fixture.groups[1]!.links;
  const groups = fixture.groups.map((group) =>
    group.id === "workshops" ? { ...group, links: [first, embed, ...rest] } : group,
  );
  return { embed, first: first!, rest, profile: { ...fixture, groups } };
}

test("003 C5 C6 C7 renders an embed between two cards", async () => {
  const { embed, first, rest, profile } = withEmbed("Intro video");
  const { html } = await load(() => Response.json(profile));

  const rel = "noopener noreferrer nofollow ugc";
  const items = await select(html, "ul.cards > li > a, ul.cards > li > iframe");
  expect<unknown>(
    items.map(({ attrs }) => attrs.src ?? attrs.href),
  ).toEqual([first.url, embed.embed_url, embed.url, ...rest.map(({ url }) => url)]);
  expect(await select(html, "ul.cards > li")).toHaveLength(4);
  expect(await select(html, "ul.cards")).toHaveLength(1);

  expect(items[1]?.attrs).toMatchObject({
    src: embed.embed_url,
    title: "Intro video",
    loading: "lazy",
    referrerpolicy: "strict-origin-when-cross-origin",
    sandbox:
      "allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox",
  });
  expect(items[2]?.text).toBe("Intro video");
  expect(items[2]?.attrs).toMatchObject({ href: embed.url, rel });
});

test("C18 marks an embed's own link for the click script, in page order", async () => {
  const { embed, first, rest, profile } = withEmbed("Intro video");
  const { html } = await load(() => Response.json(profile));
  const links = await select(html, "ul.cards a");
  expect<unknown>(links.map(({ attrs }) => attrs["data-link-id"])).toEqual(
    [first, embed, ...rest].map(({ id }) => id),
  );
});

test("003 C8 escapes markup in an embed title", async () => {
  const { profile } = withEmbed('"><script>alert(1)</script>');
  const { html } = await load(() => Response.json(profile));
  expect(await select(html, "iframe")).toHaveLength(1);
  // Only the share and click scripts: the title adds no element.
  expect(await select(html, "script")).toHaveLength(2);
  const items = await select(html, "ul.cards > li > a");
  expect(items[1]?.text).toContain("&lt;script&gt;alert(1)&lt;/script&gt;");
});

test("003 C8 no source file uses set:html", async () => {
  const src = `${webDir}src/`;
  const files = [...new Glob("**/*").scanSync(src)];
  expect(files.length).toBeGreaterThan(0);
  for (const file of files) {
    expect({ file, found: (await Bun.file(src + file).text()).includes("set:html") })
      .toEqual({ file, found: false });
  }
});

test("003 C9 the standard fixture renders no iframe", async () => {
  const { html } = await load(() => Response.json(fixture));
  expect(await select(html, "iframe")).toEqual([]);
});

test("does not render a group with no links", async () => {
  const profile = structuredClone(fixture);
  profile.groups[1]!.links = [];
  const { html } = await load(() => Response.json(profile));
  const headings = await select(html, "main section h2");
  expect(headings.map((heading) => heading.text)).toEqual([
    "Buildcamp",
    "Find me online",
  ]);
});

test("W5 unknown username is a 404 page", async () => {
  const { status, html } = await load(() =>
    Response.json({ error: "profile_not_found" }, { status: 404 }),
  );
  expect(status).toBe(404);
  expect((await select(html, "h1"))[0]?.text).toBe("Profile not found");
});

test("W5 API failure is a 503 page with no internal detail", async () => {
  const { status, html } = await load(
    () => new Response("secret stack trace", { status: 500 }),
  );
  expect(status).toBe(503);
  expect((await select(html, "h1"))[0]?.text).toBe(
    "This page is unavailable. Try again shortly.",
  );
  expect(html).not.toContain("secret");
  expect(html).not.toContain("API returned");
});

async function loadStats(
  handler: (request: Request) => Response,
  authorization?: string,
) {
  respond = handler;
  const response = await fetch(`${origin}/stats`, {
    headers: authorization ? { authorization } : {},
  });
  const html = await response.text();
  expect(response.headers.get("cache-control")).toBe("no-store");
  const [robots] = await select(html, 'meta[name="robots"]');
  expect(robots?.attrs.content).toBe("noindex");
  expect(await select(html, "script")).toEqual([]);
  return { response, html };
}

test("C15 /stats passes the credentials to the API and is not a profile", async () => {
  const requests: [string, string | null][] = [];
  const { response } = await loadStats((request) => {
    const { pathname } = new URL(request.url);
    requests.push([pathname, request.headers.get("authorization")]);
    return Response.json(analytics);
  }, "Basic abc");
  expect(response.status).toBe(200);
  expect(requests).toEqual([["/api/analytics", "Basic abc"]]);
});

test("C15 an API 401 asks for the password", async () => {
  const { response, html } = await loadStats(() =>
    Response.json({ error: "unauthorized" }, { status: 401 }),
  );
  expect(response.status).toBe(401);
  expect(response.headers.get("www-authenticate")).toStartWith("Basic ");
  expect((await select(html, "h1"))[0]?.text).toBe("Password required");
});

test("C15 an API failure is a 503 page with no internal detail", async () => {
  const { response, html } = await loadStats(
    () => new Response("secret stack trace", { status: 500 }),
  );
  expect(response.status).toBe(503);
  expect(response.headers.get("www-authenticate")).toBeNull();
  expect((await select(html, "h1"))[0]?.text).toBe(
    "This page is unavailable. Try again shortly.",
  );
  expect(html).not.toContain("secret");
  expect(html).not.toContain("API returned");
});

const texts = async (html: string, selector: string) =>
  (await select(html, selector)).map(({ text }) => text.trim());

test("C16 /stats shows the totals, then the three tables", async () => {
  const { html } = await loadStats(() => Response.json(analytics));
  expect(await texts(html, "dt")).toEqual(["Clicks", "Daily visitors"]);
  expect(await texts(html, "dd")).toEqual(["12", "7"]);
  expect(await texts(html, "h2")).toEqual(["Links", "Referrers", "Campaigns"]);
  expect(await select(html, "table")).toHaveLength(3);
  expect(await texts(html, 'thead th[scope="col"]')).toEqual([
    ...["Link", "Clicks", "Daily visitors"],
    ...["Site", "Clicks"],
    ...["Source / medium", "Campaign", "Clicks"],
  ]);
  const cells = await texts(html, "tbody th, tbody td");
  expect(cells.slice(0, 3)).toEqual(["Maven", "5", "4"]);
  expect(cells.slice(9 * 3)).toEqual([
    ...["www.linkedin.com", "8", "Direct", "3", "news.example", "1"],
    ...["newsletter / email", "launch", "3", "x / None", "None", "2"],
  ]);
});

test("C16 /stats says when there are no clicks or no campaigns", async () => {
  const none = { ...analytics, clicks: 0, visitors: 0, referrers: [], campaigns: [] };
  const empty = await loadStats(() => Response.json(none));
  expect(empty.html).toContain("No clicks yet.");
  expect(await select(empty.html, "table")).toEqual([]);

  const direct = await loadStats(() => Response.json({ ...analytics, campaigns: [] }));
  expect(direct.html).not.toContain("No clicks yet.");
  expect(direct.html).toContain("No clicks from campaigns yet.");
});

test("C16 /stats shows HTML in visitor text as text", async () => {
  const attack = "<img src=x onerror=alert(1)>";
  const { html } = await loadStats(() =>
    Response.json({
      ...analytics,
      referrers: [{ host: attack, clicks: 1 }],
      campaigns: [{ source: attack, medium: attack, campaign: attack, clicks: 1234 }],
    }),
  );
  expect(await select(html, "img")).toEqual([]);
  expect(html.split("&lt;img src=x onerror=alert(1)&gt;")).toHaveLength(5);
  expect((await texts(html, "tbody td")).at(-1)).toBe("1,234");
});

test.each([
  [200, () => Response.json(fixture)],
  [404, () => Response.json({}, { status: 404 })],
  [503, () => new Response("", { status: 500 })],
])("favicon C1 the %d page links one SVG icon", async (expected, handler) => {
  const { status, html } = await load(handler);
  expect(status).toBe(expected);
  const icons = await select(html, 'link[rel="icon"]');
  expect(icons).toHaveLength(1);
  expect(icons[0]?.attrs).toMatchObject({
    href: "/favicon.svg",
    type: "image/svg+xml",
  });
});

test("favicon C2 the server sends the file without calling the API", async () => {
  let apiCalls = 0;
  respond = () => {
    apiCalls++;
    return Response.json(fixture);
  };
  const response = await fetch(`${origin}/favicon.svg`);
  expect(response.status).toBe(200);
  expect(response.headers.get("content-type")).toStartWith("image/svg+xml");
  expect(await response.text()).toContain("<svg");
  expect(apiCalls).toBe(0);
});

test("avatar C3 renders one photo between the Share button and the name", async () => {
  const avatar_url = "/avatars/someone.webp";
  const { html } = await load(() => Response.json({ ...fixture, avatar_url }));
  const images = await select(html, "img");
  expect(images).toHaveLength(1);
  expect(images[0]?.attrs).toMatchObject({
    src: avatar_url,
    alt: "Photo of Param Harrison",
  });
  const elements = await select(html, "#share-open, img, h1");
  expect(elements.map(({ attrs, text }) => attrs.src ?? text)).toEqual([
    "Share",
    avatar_url,
    "Param Harrison",
  ]);
});

test("avatar C4 renders the default with an empty alt when there is no photo", async () => {
  const { html } = await load(() =>
    Response.json({ ...fixture, avatar_url: null }),
  );
  const images = await select(html, "img");
  expect(images).toHaveLength(1);
  expect(images[0]?.attrs).toMatchObject({
    src: "/avatars/default.svg",
    alt: "",
  });
});

test.each(
  [fixture.avatar_url, "/avatars/default.svg"].filter((path) => path !== null),
)("avatar C5 the server sends %s without calling the API", async (path) => {
  let apiCalls = 0;
  respond = () => {
    apiCalls++;
    return Response.json(fixture);
  };
  const response = await fetch(origin + path);
  expect(response.status).toBe(200);
  expect(response.headers.get("content-type")).toStartWith("image/");
  expect(apiCalls).toBe(0);
});

test.each([404, 500])("avatar C9 an API %d renders no avatar", async (status) => {
  const { html } = await load(() => Response.json({}, { status }));
  expect(await select(html, "h1")).toHaveLength(1);
  expect(await select(html, "img")).toEqual([]);
});
