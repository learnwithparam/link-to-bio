//! Profile shapes and content. The copy comes from `spec/01-links.md`.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Profile {
    pub username: &'static str,
    pub name: &'static str,
    pub bio: &'static str,
    /// A path on the web app, or `None` when there is no photo.
    pub avatar_url: Option<&'static str>,
    pub groups: &'static [Group],
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub id: &'static str,
    pub title: &'static str,
    pub layout: Layout,
    pub links: &'static [Link],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    Featured,
    Cards,
    Pills,
}

#[derive(Debug, Serialize)]
pub struct Link {
    pub id: &'static str,
    pub title: &'static str,
    pub description: Option<&'static str>,
    pub price_usd: Option<u32>,
    pub url: &'static str,
    /// An allowlisted provider URL shows a widget; `None` shows an ordinary link.
    pub embed_url: Option<&'static str>,
}

pub fn find(username: &str) -> Option<&'static Profile> {
    (username == LEARNWITHPARAM.username).then_some(&LEARNWITHPARAM)
}

/// Every link, in the order the page shows them.
pub fn links() -> impl Iterator<Item = &'static Link> {
    LEARNWITHPARAM.groups.iter().flat_map(|group| group.links)
}

const fn offer(
    id: &'static str,
    title: &'static str,
    price_usd: u32,
    url: &'static str,
    description: &'static str,
) -> Link {
    Link {
        id,
        title,
        description: Some(description),
        price_usd: Some(price_usd),
        url,
        embed_url: None,
    }
}

const fn social(id: &'static str, title: &'static str, url: &'static str) -> Link {
    Link {
        id,
        title,
        description: None,
        price_usd: None,
        url,
        embed_url: None,
    }
}

static LEARNWITHPARAM: Profile = Profile {
    username: "learnwithparam",
    name: "Param Harrison",
    bio: "Founder at KaaS.team, engineering leader and Agentic AI educator.",
    avatar_url: Some("/avatars/learnwithparam.jpg"),
    groups: &[
        Group {
            id: "buildcamp",
            title: "Buildcamp",
            layout: Layout::Featured,
            links: &[offer(
                "agentic-ai-buildcamp",
                "Agentic AI Buildcamp for Engineers & PMs",
                1350,
                "https://maven.com/learnwithparam/agentic-ai-buildcamp",
                "A 4-week live cohort where you design, build and deploy two production agentic AI systems.",
            )],
        },
        Group {
            id: "workshops",
            title: "Workshops",
            layout: Layout::Cards,
            links: &[
                offer(
                    "ai-sdlc-software-factory",
                    "Build an AI SDLC Software Factory with Claude Code",
                    350,
                    "https://maven.com/learnwithparam/claude-code-software-factory",
                    "A 1-day lab wiring CLAUDE.md, skills, worktrees and hooks that turn issues into tested PRs.",
                ),
                offer(
                    "agentic-ai-system-design",
                    "Agentic AI System Design for Engineers & PMs",
                    350,
                    "https://maven.com/learnwithparam/design-agentic-ai-systems",
                    "Design a production agentic architecture for one real workflow: roles, models, MCP tools, approvals and token cost.",
                ),
                offer(
                    "ai-agent-governance",
                    "AI Agent Governance in Production",
                    350,
                    "https://maven.com/learnwithparam/ai-agent-governance-in-production",
                    "Implement agent identity, RBAC permissions, guardrails, durable work and traces in code.",
                ),
            ],
        },
        Group {
            id: "social",
            title: "Find me online",
            layout: Layout::Pills,
            links: &[
                social("maven", "Maven", "https://maven.com/learnwithparam"),
                social(
                    "linkedin",
                    "LinkedIn",
                    "https://www.linkedin.com/in/paramanantham",
                ),
                social("x", "X", "https://x.com/learnwithparam"),
                social("github", "GitHub", "https://github.com/learnwithparam"),
                social("website", "Website", "https://learnwithparam.com"),
            ],
        },
    ],
};
