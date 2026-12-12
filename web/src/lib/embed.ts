// Whole-string patterns, so a credential, port, query or other host never matches.
const providers = {
  youtube: /^https:\/\/www\.youtube-nocookie\.com\/embed\/[\w-]+$/,
  substack: /^https:\/\/[a-z\d]([a-z\d-]*[a-z\d])?\.substack\.com\/embed$/,
  calendly: /^https:\/\/calendly\.com\/[\w-]+(\/[\w-]+)?$/,
};

export type EmbedProvider = keyof typeof providers;

/** The provider of an allowlisted embed URL, or undefined for any other URL. */
export function embedProvider(url: string): EmbedProvider | undefined {
  return (Object.keys(providers) as EmbedProvider[]).find((provider) =>
    providers[provider].test(url),
  );
}
