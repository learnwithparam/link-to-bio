# Spec 01: Links page

One public page at `/learnwithparam` that shows Param's courses, workshops and social links in three groups.

Status: approved on 2026-12-12. Prices and URLs checked against the live pages on 2026-12-12.

## Scope

In: the public page, the links below, and the API route that serves them.

Added later: click analytics and its database, in job `002-click-analytics`.

Out: sign-in, editing links, dates and seat counts, other users' profiles.

## Content

This section is the source for the copy. Groups and links appear in this order.

### Header

- Avatar: `/avatars/learnwithparam.jpg`, a photo of Param kept in `web/public/avatars/`
- Name: `Param Harrison`
- Bio: `Founder at KaaS.team, engineering leader and Agentic AI educator.`

### Group 1: Buildcamp (`featured`)

| id | Title | Price | URL |
| --- | --- | --- | --- |
| `agentic-ai-buildcamp` | Agentic AI Buildcamp for Engineers & PMs | $1,350 | https://maven.com/learnwithparam/agentic-ai-buildcamp |

Description: `A 4-week live cohort where you design, build and deploy two production agentic AI systems.`

### Group 2: Workshops (`cards`)

| id | Title | Price | URL |
| --- | --- | --- | --- |
| `ai-sdlc-software-factory` | Build an AI SDLC Software Factory with Claude Code | $350 | https://maven.com/learnwithparam/claude-code-software-factory |
| `agentic-ai-system-design` | Agentic AI System Design for Engineers & PMs | $350 | https://maven.com/learnwithparam/design-agentic-ai-systems |
| `ai-agent-governance` | AI Agent Governance in Production | $350 | https://maven.com/learnwithparam/ai-agent-governance-in-production |

The governance title is deliberately shorter than Maven's, which adds "for Builders and Leaders".

Descriptions:

- `ai-sdlc-software-factory`: `A 1-day lab wiring CLAUDE.md, skills, worktrees and hooks that turn issues into tested PRs.`
- `agentic-ai-system-design`: `Design a production agentic architecture for one real workflow: roles, models, MCP tools, approvals and token cost.`
- `ai-agent-governance`: `Implement agent identity, RBAC permissions, guardrails, durable work and traces in code.`

### Group 3: Find me online (`pills`)

| id | Title | URL |
| --- | --- | --- |
| `maven` | Maven | https://maven.com/learnwithparam |
| `linkedin` | LinkedIn | https://www.linkedin.com/in/paramanantham |
| `x` | X | https://x.com/learnwithparam |
| `github` | GitHub | https://github.com/learnwithparam |
| `website` | Website | https://learnwithparam.com |

GitHub was requested twice, as a link and as a social. It appears once, here.

## Behavior

### API

`GET /api/profiles/{username}` returns the profile. The content lives in one Rust module until a later spec adds editing.

```json
{
  "username": "learnwithparam",
  "name": "Param Harrison",
  "bio": "...",
  "avatar_url": "/avatars/learnwithparam.jpg",
  "groups": [
    {
      "id": "workshops",
      "title": "Workshops",
      "layout": "cards",
      "links": [
        {
          "id": "ai-agent-governance",
          "title": "AI Agent Governance in Production",
          "description": "...",
          "price_usd": 350,
          "url": "https://maven.com/learnwithparam/ai-agent-governance-in-production"
        }
      ]
    }
  ]
}
```

- Group ids are `buildcamp`, `workshops` and `social`. `layout` is `featured`, `cards` or `pills`.
- `avatar_url` is a path on the web app, `/avatars/<file>`, or `null` when there is no photo.
- `description` and `price_usd` are `null` on social links.
- An unknown username returns 404 with `{"error": "profile_not_found"}`.

### Web

- `/[username]` renders on request from the API, with no client JavaScript except the share script and the script that reports link clicks.
- The avatar's `alt` is `Photo of Param Harrison`. A `null` `avatar_url` shows `/avatars/default.svg` with an empty `alt`.
- `price_usd` renders as `$350` and `$1,350`. A `null` price or description renders no element.
- Links open in the same tab with `rel="noopener noreferrer nofollow ugc"`.
- An unknown username shows a "Profile not found" page with status 404.
- If the API is down, the page says "This page is unavailable. Try again shortly." with status 503 and no internal detail.
- A group with no links is not rendered.
- The page title is `Param Harrison | Links` and the meta description is the bio.

## Design

All values are tokens from `design.md`.

```text
              (photo)
          Param Harrison
     Founder at KaaS.team, ...

  Buildcamp
  +--------------------------------+
  | Agentic AI Buildcamp    $1,350 |  lilac
  | A 4-week live cohort...        |
  +--------------------------------+

  Workshops
  +--------------------------------+
  | Build an AI SDLC...       $350 |  white
  | A 1-day lab...                 |
  +--------------------------------+
  (two more)

  Find me online
  (Maven) (LinkedIn) (X) (GitHub) (Website)
```

| Element | Surface | Text | Type | Shape |
| --- | --- | --- | --- | --- |
| Page | forest | white | `--text-body-lg` | one centered column, 640px max |
| Avatar | forest | | | 96px circle: `--avatar-size`, `--radius-pill`, `--shadow-soft` |
| Name (`h1`) | forest | lime | `--text-display-xl` | |
| Bio | forest | white | `--text-body-lg` | |
| Group title (`h2`) | forest | lime | `--text-heading-md` | |
| Featured card | lilac | ink, plum price | `--text-display-lg` title | `--radius-xl`, `--space-6` padding |
| Workshop card | white | ink, slate description | `--text-heading-sm` title | `--radius-lg`, `--space-5` padding |
| Social pill | white | ink | `--text-body-lg` | `--radius-pill`, at least 44px tall |

- Spacing: `--space-4` under the avatar, `--space-4` between cards, `--space-3` between pills, `--space-10` between groups, `--space-4` page gutter on mobile.
- The whole card is one link. Its title wraps and is never cut off. The price stays on one line, top right.
- Each group is a `section` labelled by its `h2`, with its links in a `ul`.
- Hover: `translateY(-2px)` with `--shadow-crisp`; white cards and pills turn lilac, the lilac card turns white. Press: `scale(0.985)`.
- Focus: 2px lime outline, 3px offset. The offset puts it on the forest canvas.
- Under `prefers-reduced-motion`, color changes stay and movement stops.
- Social pills are text only. Icons can come later.

## Testing criteria

### API (`cargo test`, through the router)

- [x] A1. `GET /api/profiles/learnwithparam` returns 200 and JSON matching a checked-in fixture.
- [x] A2. The groups are `buildcamp`, `workshops`, `social`, in that order, with 1, 3 and 5 links.
- [x] A3. Every link id and URL is unique, and every URL parses as `https`.
- [x] A4. Every buildcamp and workshop link has a description and a price. No social link has either.
- [x] A5. An unknown username returns 404 with `profile_not_found`.

### Web (`bun test`)

- [x] W1. The typed API module parses the same fixture as A1, so a shape change fails on one side.
- [x] W2. It maps 404, 5xx, network failure and malformed JSON to the right error state.
- [x] W3. Prices format as `$350` and `$1,350`; `null` renders nothing.
- [x] W4. The rendered page has 9 profile links in order, each with the right `href` and `rel`.
- [x] W5. Unknown username gives 404 and API down gives 503, each with its message.

### Browser (run by hand before done)

- [x] B1. At 320, 768 and 1280px there is no horizontal scroll or clipped text.
- [x] B2. Tab reaches all 9 links in visual order with a visible focus ring, and Enter opens each one.
- [x] B3. An accessibility scan reports no WCAG AA violations.
- [x] B4. With JavaScript disabled, every link shows and works.
- [x] B5. With reduced motion on, nothing moves on hover or press.
- [x] B6. Each of the 9 links opens the intended page, and Maven prices match this spec.

### Done

- [x] `make check` passes with no warnings and runs the API and web tests. This change creates the `Makefile` and adds `bun test` to the `web/` commands in `AGENTS.md`.
- [x] All browser checks pass against the running app.
