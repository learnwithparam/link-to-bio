import { expect, test } from "bun:test";
import fixture from "../../api/tests/fixtures/click.json";
import { clickRequest } from "../src/lib/click";

const page = "http://127.0.0.1:8082/learnwithparam";

test("C1 builds the body that the API accepts, with only the referrer's origin", () => {
  expect<unknown>(
    clickRequest(
      "ai-agent-governance",
      `${page}?utm_source=newsletter&utm_medium=email&utm_campaign=launch&utm_term=&other=1`,
      "https://www.linkedin.com/feed/?private=1",
    ),
  ).toEqual(fixture);
});

test("sends null for a direct visit with no UTM values", () => {
  expect(clickRequest("x", page, "")).toEqual({
    link_id: "x",
    referrer: null,
    utm_source: null,
    utm_medium: null,
    utm_campaign: null,
    utm_term: null,
    utm_content: null,
  });
});

test("C2 cuts long UTM values to the API's limit instead of losing the click", () => {
  const long = encodeURIComponent("🎉".repeat(150));
  const { utm_source } = clickRequest("x", `${page}?utm_source=${long}`, "");
  expect(utm_source).toBe("🎉".repeat(100));
});
