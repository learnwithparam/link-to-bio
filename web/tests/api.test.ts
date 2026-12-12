import { afterAll, beforeEach, describe, expect, test } from "bun:test";
import analytics from "../../api/tests/fixtures/analytics.json";
import fixture from "../../api/tests/fixtures/profile.json";
import { getAnalytics, getProfile } from "../src/lib/api";
import { formatPrice } from "../src/lib/price";

let respond: (request: Request) => Response;
const api = Bun.serve({ port: 0, fetch: (request) => respond(request) });

beforeEach(() => {
  process.env.API_URL = api.url.href;
});
afterAll(() => {
  delete process.env.API_URL;
  return api.stop(true);
});

describe("getProfile", () => {
  test("W1 parses the API fixture without losing a field", async () => {
    respond = () => Response.json(fixture);
    expect<unknown>(await getProfile("learnwithparam")).toEqual({
      state: "ok",
      profile: fixture,
    });
  });

  test("encodes the username into one path segment", async () => {
    let path = "";
    respond = (request) => {
      path = new URL(request.url).pathname;
      return Response.json({}, { status: 404 });
    };
    await getProfile("a/b?c");
    expect(path).toBe("/api/profiles/a%2Fb%3Fc");
  });

  test("W2 maps 404 to not_found", async () => {
    respond = () =>
      Response.json({ error: "profile_not_found" }, { status: 404 });
    expect(await getProfile("nobody")).toEqual({ state: "not_found" });
  });

  const withUrl = (url: string) => {
    const copy = structuredClone(fixture);
    copy.groups[0]!.links[0]!.url = url;
    return copy;
  };

  test.each<[string, () => Response]>([
    ["500", () => new Response("boom", { status: 500 })],
    ["503", () => new Response("boom", { status: 503 })],
    ["malformed JSON", () => new Response("{")],
    ["the wrong shape", () => Response.json({ username: "x" })],
    ["a script URL", () => Response.json(withUrl("javascript:alert(1)"))],
  ])("W2 maps %s to unavailable", async (_name, handler) => {
    respond = handler;
    expect((await getProfile("learnwithparam")).state).toBe("unavailable");
  });

  const withAvatar = (avatar_url: unknown) => ({ ...fixture, avatar_url });

  test.each([null, "/avatars/someone.webp"])(
    "avatar C2 accepts %p",
    async (avatar_url) => {
      respond = () => Response.json(withAvatar(avatar_url));
      expect<unknown>(await getProfile("learnwithparam")).toEqual({
        state: "ok",
        profile: withAvatar(avatar_url),
      });
    },
  );

  // JSON drops an undefined value, so the last case is a missing field.
  test.each([
    "https://example.com/a.jpg",
    "//example.com/a.jpg",
    "javascript:alert(1)",
    "/avatars/../a.jpg",
    "/avatars//example.com/a.jpg",
    undefined,
  ])("avatar C2 maps %p to unavailable", async (avatar_url) => {
    respond = () => Response.json(withAvatar(avatar_url));
    expect((await getProfile("learnwithparam")).state).toBe("unavailable");
  });

  const withEmbed = (embed_url: string, group = 1) => {
    const groups = fixture.groups.map(({ links, ...rest }, index) => ({
      ...rest,
      links: links.map((link, position) =>
        index === group && position === 0 ? { ...link, embed_url } : link,
      ),
    }));
    return { ...fixture, groups };
  };

  test.each([
    "https://www.youtube-nocookie.com/embed/aqz-KE-bpKQ",
    "https://example.substack.com/embed",
    "https://calendly.com/example",
    "https://calendly.com/example/30min",
  ])("003 C3 accepts the embed %s", async (url) => {
    const profile = withEmbed(url);
    respond = () => Response.json(profile);
    expect<unknown>(await getProfile("learnwithparam")).toEqual({
      state: "ok",
      profile,
    });
  });

  test.each([
    "http://www.youtube-nocookie.com/embed/x",
    "javascript:alert(1)",
    "data:text/html,x",
    "https://evil.example/embed/x",
    "https://calendly.com.evil.example/x",
    "https://evilsubstack.com/embed",
    "https://user@calendly.com/x",
    "https://calendly.com:8443/x",
    "https://a.b.substack.com/embed",
    "https://calendly.com/",
    "https://calendly.com/x\n",
    "https://calendly.com/../x",
    "",
  ])("003 C4 maps the embed %j to unavailable", async (url) => {
    respond = () => Response.json(withEmbed(url));
    expect((await getProfile("learnwithparam")).state).toBe("unavailable");
  });

  test.each([0, 2])("003 rejects an embed outside cards, group %d", async (group) => {
    respond = () => Response.json(withEmbed("https://calendly.com/x", group));
    expect((await getProfile("learnwithparam")).state).toBe("unavailable");
  });

  test("W2 maps a network failure to unavailable", async () => {
    const closed = Bun.serve({ port: 0, fetch: () => new Response() });
    process.env.API_URL = closed.url.href;
    await closed.stop(true);
    expect((await getProfile("learnwithparam")).state).toBe("unavailable");
  });
});

describe("getAnalytics", () => {
  test("C14 parses the API fixture and passes the credentials on", async () => {
    let authorization: string | null = "";
    respond = (request) => {
      authorization = request.headers.get("authorization");
      return Response.json(analytics);
    };
    const ok = { state: "ok", analytics };
    expect<unknown>(await getAnalytics("Basic abc")).toEqual(ok);
    expect(authorization).toBe("Basic abc");
    await getAnalytics(null);
    expect(authorization).toBeNull();
  });

  test.each<[string, string, () => Response]>([
    ["401", "unauthorized", () => new Response("no", { status: 401 })],
    ["500", "unavailable", () => new Response("boom", { status: 500 })],
    ["503", "unavailable", () => new Response("boom", { status: 503 })],
    ["malformed JSON", "unavailable", () => new Response("{")],
    ["the wrong shape", "unavailable", () => Response.json({ days: 30 })],
  ])("C14 maps %s to %s", async (_name, state, handler) => {
    respond = handler;
    expect<string>((await getAnalytics("Basic abc")).state).toBe(state);
  });

  test("C14 maps a network failure to unavailable", async () => {
    const closed = Bun.serve({ port: 0, fetch: () => new Response() });
    process.env.API_URL = closed.url.href;
    await closed.stop(true);
    expect((await getAnalytics(null)).state).toBe("unavailable");
  });
});

test("W3 formats prices", () => {
  expect(formatPrice(350)).toBe("$350");
  expect(formatPrice(1350)).toBe("$1,350");
  expect(formatPrice(null)).toBeNull();
});
