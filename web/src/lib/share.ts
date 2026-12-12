import { encode } from "uqr";

const QUIET_ZONE = 4;

export type ShareTarget = "x" | "linkedin" | "whatsapp" | "email";

/** The page's public address: origin and path, without the query string or hash. */
export function profileUrl(href: string): string {
  const { origin, pathname } = new URL(href);
  return origin + pathname;
}

// Not URLSearchParams: it writes a space as "+", which mail clients show literally.
function query(params: Record<string, string>): string {
  return Object.entries(params)
    .map(([key, value]) => `${key}=${encodeURIComponent(value)}`)
    .join("&");
}

export function shareLinks(
  url: string,
  name: string,
): Record<ShareTarget, string> {
  const text = `${name} ${url}`;
  return {
    x: `https://x.com/intent/tweet?${query({ url, text: name })}`,
    linkedin: `https://www.linkedin.com/sharing/share-offsite/?${query({ url })}`,
    whatsapp: `https://wa.me/?${query({ text })}`,
    email: `mailto:?${query({ subject: name, body: text })}`,
  };
}

/** A QR code as SVG path data, one unit per module, with the quiet zone included. */
export function qrCode(text: string): { size: number; path: string } {
  const { data, size } = encode(text, { ecc: "M", border: QUIET_ZONE });
  const path = data
    .flatMap((row, y) => row.map((dark, x) => (dark ? `M${x} ${y}h1v1h-1z` : "")))
    .join("");
  return { size, path };
}
