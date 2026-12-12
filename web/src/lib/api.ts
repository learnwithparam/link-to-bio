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

export type Link = z.infer<typeof linkSchema>;
export type Group = z.infer<typeof groupSchema>;
export type Profile = z.infer<typeof profileSchema>;

export type ProfileResult =
  | { state: "ok"; profile: Profile }
  | { state: "not_found" }
  | { state: "unavailable"; cause: unknown };

const TIMEOUT_MS = 5000;

export async function getProfile(username: string): Promise<ProfileResult> {
  const base = process.env.API_URL ?? "http://127.0.0.1:8083";
  try {
    const response = await fetch(
      new URL(`/api/profiles/${encodeURIComponent(username)}`, base),
      { signal: AbortSignal.timeout(TIMEOUT_MS) },
    );
    if (response.status === 404) return { state: "not_found" };
    if (!response.ok) throw new Error(`API returned ${response.status}`);
    return { state: "ok", profile: profileSchema.parse(await response.json()) };
  } catch (cause) {
    return { state: "unavailable", cause };
  }
}
