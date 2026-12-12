// Kept out of api.ts, which would ship its schemas to every visitor.

const MAX_UTM_CHARS = 100;

const utmKeys = [
  "utm_source",
  "utm_medium",
  "utm_campaign",
  "utm_term",
  "utm_content",
] as const;

export type ClickRequest = {
  link_id: string;
  referrer: string | null;
} & Record<(typeof utmKeys)[number], string | null>;

/** The body of `POST /api/click`, trimmed so that a long URL does not lose the click. */
export function clickRequest(
  linkId: string,
  pageUrl: string,
  referrer: string,
): ClickRequest {
  const { searchParams } = new URL(pageUrl);
  const utm = Object.fromEntries(
    utmKeys.map((key) => {
      const characters = [...(searchParams.get(key) ?? "")];
      return [key, characters.slice(0, MAX_UTM_CHARS).join("") || null];
    }),
  ) as Record<(typeof utmKeys)[number], string | null>;
  return {
    link_id: linkId,
    // The API stores only the host, so the path never leaves the browser.
    referrer: referrer ? new URL(referrer).origin : null,
    ...utm,
  };
}
