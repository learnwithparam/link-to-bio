//! Who clicked, as a hash that cannot be linked across days, and how often.

use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::http::HeaderMap;
use sha2::{Digest, Sha256};

pub type VisitorHash = [u8; 32];
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;
const WINDOW: Duration = Duration::from_secs(60);
const MAX_CLICKS_PER_WINDOW: usize = 60;
const MAX_TRACKED_VISITORS: usize = 10_000;

/// Time since the Unix epoch, in UTC.
pub fn since_epoch(clock: &Clock) -> Duration {
    clock().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// The visitor's address. A proxy on this machine appends it to `X-Forwarded-For`,
/// so only the last entry is trusted, and only from a loopback peer.
pub fn client_ip(peer: SocketAddr, headers: &HeaderMap) -> IpAddr {
    let peer = peer.ip().to_canonical();
    if !peer.is_loopback() {
        return peer;
    }
    headers
        .get_all("x-forwarded-for")
        .iter()
        .next_back()
        .and_then(|value| value.to_str().ok()?.rsplit(',').next()?.trim().parse().ok())
        .map_or(peer, |ip: IpAddr| ip.to_canonical())
}

struct DailySalt {
    day: u64,
    bytes: [u8; 32],
}

/// Hashes visitors with a random salt that lives only here and changes each UTC day.
#[derive(Default)]
pub struct Hasher(Mutex<Option<DailySalt>>);

impl Hasher {
    pub fn hash(
        &self,
        clock: &Clock,
        ip: IpAddr,
        user_agent: &[u8],
    ) -> Result<VisitorHash, getrandom::Error> {
        let mut salt = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Read under the lock, so requests around midnight cannot swap the salt back.
        let day = since_epoch(clock).as_secs() / SECONDS_PER_DAY;
        let bytes = match &*salt {
            Some(current) if current.day == day => current.bytes,
            _ => {
                let mut bytes = [0; 32];
                getrandom::fill(&mut bytes)?;
                *salt = Some(DailySalt { day, bytes });
                bytes
            }
        };
        let ip = match ip {
            IpAddr::V4(ip) => ip.to_ipv6_mapped(),
            IpAddr::V6(ip) => ip,
        };
        Ok(Sha256::new()
            .chain_update(bytes)
            .chain_update(ip.octets())
            .chain_update(user_agent)
            .finalize()
            .into())
    }
}

/// Allows each visitor 60 clicks in any 60 seconds.
#[derive(Default)]
pub struct Limiter(Mutex<Recent>);

#[derive(Default)]
struct Recent {
    clicks: HashMap<VisitorHash, VecDeque<Duration>>,
    swept_at: Duration,
}

impl Limiter {
    pub fn allow(&self, visitor: VisitorHash, now: Duration) -> bool {
        let mut recent = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let expired = |at: &Duration| now.saturating_sub(*at) >= WINDOW;

        if expired(&recent.swept_at) {
            recent
                .clicks
                .retain(|_, clicks| clicks.back().is_some_and(|at| !expired(at)));
            recent.swept_at = now;
        }
        // When full, new visitors are refused until the next sweep: losing a few
        // clicks is better than letting a flood of fake visitors take the memory.
        if recent.clicks.len() >= MAX_TRACKED_VISITORS && !recent.clicks.contains_key(&visitor) {
            return false;
        }
        let clicks = recent.clicks.entry(visitor).or_default();
        while clicks.front().is_some_and(expired) {
            clicks.pop_front();
        }
        if clicks.len() >= MAX_CLICKS_PER_WINDOW {
            return false;
        }
        clicks.push_back(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visitor(n: usize) -> VisitorHash {
        Sha256::digest(n.to_be_bytes()).into()
    }

    #[test]
    fn c8_limiter_slides_with_the_last_60_seconds() {
        let limiter = Limiter::default();
        let at = |seconds: u64| Duration::from_secs(1_000_000 + seconds);
        for _ in 0..30 {
            assert!(limiter.allow(visitor(1), at(0)));
        }
        for _ in 0..30 {
            assert!(limiter.allow(visitor(1), at(50)));
        }
        assert!(!limiter.allow(visitor(1), at(59)));
        // The first 30 have expired. The 30 from second 50 still count.
        for _ in 0..30 {
            assert!(limiter.allow(visitor(1), at(60)));
        }
        assert!(!limiter.allow(visitor(1), at(60)));
    }

    #[test]
    fn c8_limiter_memory_is_bounded_and_freed() {
        let limiter = Limiter::default();
        let start = Duration::from_secs(1_000_000);
        for n in 0..MAX_TRACKED_VISITORS {
            assert!(limiter.allow(visitor(n), start));
        }
        assert!(!limiter.allow(visitor(MAX_TRACKED_VISITORS), start));
        assert!(limiter.allow(visitor(0), start), "known visitors still fit");
        assert_eq!(limiter.0.lock().unwrap().clicks.len(), MAX_TRACKED_VISITORS);

        assert!(limiter.allow(visitor(MAX_TRACKED_VISITORS), start + WINDOW));
        assert_eq!(limiter.0.lock().unwrap().clicks.len(), 1);
    }
}
