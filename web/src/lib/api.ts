import { z } from "astro/zod";
import { embedProvider } from "./embed";

const linkSchema = z.object({
  id: z.string(),
  title: z.string(),
  description: z.string().nullable(),
  price_usd: z.number().int().nonnegative().nullable(),
  url: z.url({ protocol: /^(https?|mailto)$/ }),
  embed_url: z
    .string()
    .refine((url) => embedProvider(url) !== undefined, "embed_url not allowed")
    .nullable(),
});

const groupSchema = z
  .object({
    id: z.string(),
    title: z.string(),
    layout: z.enum(["featured", "cards", "pills"]),
    links: z.array(linkSchema),
  })
  .refine(
    ({ layout, links }) =>
      layout === "cards" || links.every((link) => link.embed_url === null),
    "embeds need the cards layout",
  );

const profileSchema = z.object({
  username: z.string(),
  name: z.string(),
  bio: z.string(),
  // Only a file this app serves, never another host.
  avatar_url: z.string().regex(/^\/avatars\/[\w-]+\.\w+$/).nullable(),
  groups: z.array(groupSchema),
});

const count = z.number().int().nonnegative();

const analyticsSchema = z.object({
  days: count,
  clicks: count,
  visitors: count,
  links: z.array(
    z.object({
      id: z.string(),
      title: z.string(),
      clicks: count,
      visitors: count,
    }),
  ),
  referrers: z.array(z.object({ host: z.string().nullable(), clicks: count })),
  campaigns: z.array(
    z.object({
      source: z.string().nullable(),
      medium: z.string().nullable(),
      campaign: z.string().nullable(),
      clicks: count,
    }),
  ),
});

export type Link = z.infer<typeof linkSchema>;
export type Group = z.infer<typeof groupSchema>;
export type Profile = z.infer<typeof profileSchema>;

export type Analytics = z.infer<typeof analyticsSchema>;

export type ProfileResult =
  | { state: "ok"; profile: Profile }
  | { state: "not_found" }
  | { state: "unavailable"; cause: unknown };

export type AnalyticsResult =
  | { state: "ok"; analytics: Analytics }
  | { state: "unauthorized" }
  | { state: "unavailable"; cause: unknown };

const TIMEOUT_MS = 5000;

function get(path: string, headers?: Record<string, string>): Promise<Response> {
  const base = process.env.API_URL ?? "http://127.0.0.1:8083";
  return fetch(new URL(path, base), {
    headers,
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
}

export async function getProfile(username: string): Promise<ProfileResult> {
  try {
    const response = await get(`/api/profiles/${encodeURIComponent(username)}`);
    if (response.status === 404) return { state: "not_found" };
    if (!response.ok) throw new Error(`API returned ${response.status}`);
    return { state: "ok", profile: profileSchema.parse(await response.json()) };
  } catch (cause) {
    return { state: "unavailable", cause };
  }
}

/** `authorization` is the browser's own header. Only the API decides whether it is valid. */
export async function getAnalytics(
  authorization: string | null,
): Promise<AnalyticsResult> {
  try {
    const response = await get(
      "/api/analytics",
      authorization === null ? {} : { authorization },
    );
    if (response.status === 401) return { state: "unauthorized" };
    if (!response.ok) throw new Error(`API returned ${response.status}`);
    return { state: "ok", analytics: analyticsSchema.parse(await response.json()) };
  } catch (cause) {
    return { state: "unavailable", cause };
  }
}
