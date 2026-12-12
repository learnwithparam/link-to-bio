//! Clicks in SQLite, and the totals the owner sees.

use std::{
    collections::HashMap,
    error::Error,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use rusqlite::{Connection, TransactionBehavior, params};
use serde::Serialize;
use tokio::task::spawn_blocking;

use crate::{
    clicks::Origin,
    profile::{self, Link},
    visitor::VisitorHash,
};

pub type StoreError = Box<dyn Error + Send + Sync>;

/// Applied in order, once each. `user_version` in the file counts those already applied.
const MIGRATIONS: [&str; 1] = [include_str!("../migrations/001_clicks.sql")];

const DAYS: u32 = 30;

#[derive(Debug)]
pub struct Click {
    pub link_id: &'static str,
    pub at: Duration,
    pub origin: Origin,
    pub visitor: VisitorHash,
}

#[derive(Debug, Serialize)]
pub struct Analytics {
    days: u32,
    clicks: i64,
    visitors: i64,
    links: Vec<LinkTotal>,
    referrers: Vec<ReferrerTotal>,
    campaigns: Vec<CampaignTotal>,
}

#[derive(Debug, Serialize)]
struct LinkTotal {
    id: &'static str,
    title: &'static str,
    clicks: i64,
    visitors: i64,
}

#[derive(Debug, Serialize)]
struct ReferrerTotal {
    host: Option<String>,
    clicks: i64,
}

#[derive(Debug, Serialize)]
struct CampaignTotal {
    source: Option<String>,
    medium: Option<String>,
    campaign: Option<String>,
    clicks: i64,
}

#[derive(Clone)]
pub struct Store(Arc<Mutex<Connection>>);

impl Store {
    /// Opens or creates the file and brings its tables up to date. Blocks, so call it at startup.
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let mut connection = Connection::open(path)?;
        migrate(&mut connection)?;
        Ok(Self(Arc::new(Mutex::new(connection))))
    }

    pub async fn insert(&self, click: Click) -> Result<(), StoreError> {
        self.run(move |connection| insert(connection, &click)).await
    }

    /// Totals for the 30 days before `now`.
    pub async fn analytics(&self, now: Duration) -> Result<Analytics, StoreError> {
        let since = now.saturating_sub(Duration::from_secs(u64::from(DAYS) * 24 * 60 * 60));
        self.run(move |connection| analytics(connection, unix_seconds(since)))
            .await
    }

    /// Runs a query on a blocking thread, never on the async runtime.
    async fn run<T: Send + 'static>(
        &self,
        query: impl FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, StoreError> {
        let store = self.0.clone();
        let result =
            spawn_blocking(move || query(&store.lock().unwrap_or_else(PoisonError::into_inner)))
                .await?;
        Ok(result?)
    }
}

fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let applied: u32 =
        transaction.query_row("SELECT user_version FROM pragma_user_version", [], |row| {
            row.get(0)
        })?;
    for (version, migration) in (1_u32..).zip(MIGRATIONS) {
        if version > applied {
            transaction.execute_batch(migration)?;
            transaction.pragma_update(None, "user_version", version)?;
        }
    }
    transaction.commit()
}

/// SQLite integers are signed.
fn unix_seconds(at: Duration) -> i64 {
    i64::try_from(at.as_secs()).unwrap_or(i64::MAX)
}

fn insert(connection: &Connection, click: &Click) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT INTO clicks (
                 link_id, clicked_at, referrer_host,
                 utm_source, utm_medium, utm_campaign, utm_term, utm_content, visitor
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            click.link_id,
            unix_seconds(click.at),
            click.origin.referrer_host,
            click.origin.utm_source,
            click.origin.utm_medium,
            click.origin.utm_campaign,
            click.origin.utm_term,
            click.origin.utm_content,
            click.visitor,
        ])?;
    Ok(())
}

fn analytics(connection: &Connection, since: i64) -> rusqlite::Result<Analytics> {
    let (clicks, visitors) = connection.query_row(
        "SELECT COUNT(*), COUNT(DISTINCT visitor) FROM clicks WHERE clicked_at >= ?1",
        [since],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;

    let by_link: HashMap<String, (i64, i64)> = connection
        .prepare(
            "SELECT link_id, COUNT(*), COUNT(DISTINCT visitor)
             FROM clicks WHERE clicked_at >= ?1 GROUP BY link_id",
        )?
        .query_map([since], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let mut links: Vec<_> = profile::links()
        .map(|&Link { id, title, .. }| {
            let (clicks, visitors) = by_link.get(id).copied().unwrap_or_default();
            LinkTotal {
                id,
                title,
                clicks,
                visitors,
            }
        })
        .collect();
    // A stable sort, so ties keep the profile's order.
    links.sort_by_key(|link| std::cmp::Reverse(link.clicks));

    let referrers = connection
        .prepare(
            "SELECT referrer_host, COUNT(*) AS clicks
             FROM clicks WHERE clicked_at >= ?1
             GROUP BY referrer_host
             ORDER BY clicks DESC, referrer_host LIMIT 10",
        )?
        .query_map([since], |row| {
            Ok(ReferrerTotal {
                host: row.get(0)?,
                clicks: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    let campaigns = connection
        .prepare(
            "SELECT utm_source, utm_medium, utm_campaign, COUNT(*) AS clicks
             FROM clicks
             WHERE clicked_at >= ?1
               AND COALESCE(utm_source, utm_medium, utm_campaign) IS NOT NULL
             GROUP BY utm_source, utm_medium, utm_campaign
             ORDER BY clicks DESC, utm_source, utm_medium, utm_campaign LIMIT 10",
        )?
        .query_map([since], |row| {
            Ok(CampaignTotal {
                source: row.get(0)?,
                medium: row.get(1)?,
                campaign: row.get(2)?,
                clicks: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    Ok(Analytics {
        days: DAYS,
        clicks,
        visitors,
        links,
        referrers,
        campaigns,
    })
}
