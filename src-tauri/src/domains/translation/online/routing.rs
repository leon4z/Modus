// Purpose: Track anonymous in-memory health signals and select only eligible recipients.
use crate::platform::config::{FreeService, OnlineStrategy, OnlineTranslation};
use serde::Serialize;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Failure {
    Unavailable,
    RateLimited(u64),
    InvalidResponse,
}

#[derive(Default)]
struct Health {
    latency_ms: Option<f64>,
    failures: u32,
    retry_at: Option<Instant>,
    limited: bool,
}

#[derive(Default)]
pub(super) struct Router {
    health: HashMap<FreeService, Health>,
    position: f64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub service: FreeService,
    pub status: &'static str,
    pub latency_ms: Option<u64>,
    pub retry_seconds: u64,
    pub weight: f64,
}

impl Router {
    pub(super) fn record(
        &mut self,
        service: FreeService,
        outcome: Result<(), Failure>,
        elapsed: Duration,
        now: Instant,
    ) {
        let health = self.health.entry(service).or_default();
        if let Err(error) = outcome {
            health.failures = (health.failures + 1).min(5);
            let seconds = match error {
                Failure::RateLimited(retry) => retry.clamp(120, 86_400),
                _ => 30 << (health.failures - 1),
            };
            health.limited = matches!(error, Failure::RateLimited(_));
            health.retry_at = Some(now + Duration::from_secs(seconds));
        } else {
            let ms = elapsed.as_secs_f64() * 1000.0;
            health.latency_ms = Some(health.latency_ms.map_or(ms, |old| old * 0.7 + ms * 0.3));
            health.failures = health.failures.saturating_sub(1);
            health.retry_at = None;
            health.limited = false;
        }
    }

    pub(super) fn cooling(&self, service: FreeService, now: Instant) -> bool {
        self.health
            .get(&service)
            .and_then(|h| h.retry_at)
            .is_some_and(|end| end > now)
    }

    fn score(&self, service: FreeService, now: Instant) -> f64 {
        let health = self.health.get(&service);
        if self.cooling(service, now) {
            return 0.0;
        }
        // A single-segment request consumes more of the anonymous MyMemory allowance.
        let base = match service {
            FreeService::MyMemory => 0.2,
            FreeService::Youdao => 0.6,
            _ => 1.0,
        };
        let latency = health.and_then(|h| h.latency_ms).unwrap_or(800.0);
        let failures = health.map_or(0, |h| h.failures);
        base * (800.0 / latency.max(150.0)).clamp(0.25, 3.0) / (1 + failures) as f64
    }

    pub(super) fn choose(
        &mut self,
        prefs: &OnlineTranslation,
        busy: &[FreeService],
        now: Instant,
    ) -> Option<FreeService> {
        let mut candidates = Vec::new();
        let mut sum = 0.0;
        for &id in &prefs.services {
            if busy.contains(&id) {
                continue;
            }
            let score = self.score(id, now);
            if score <= 0.0 {
                continue;
            }
            if prefs.strategy == OnlineStrategy::Priority {
                return Some(id);
            }
            sum += score;
            candidates.push((id, sum));
        }
        // A low-discrepancy sequence spreads even short documents across the weighted intervals.
        let slot = self.position * sum;
        self.position = (self.position + 0.618_033_988_749_894_9).fract();
        candidates
            .into_iter()
            .find(|(_, end)| *end > slot)
            .map(|(id, _)| id)
    }

    pub(super) fn statuses(&self, prefs: &OnlineTranslation, now: Instant) -> Vec<ServiceStatus> {
        let sum: f64 = prefs.services.iter().map(|&id| self.score(id, now)).sum();
        FreeService::ALL
            .into_iter()
            .map(|service| {
                let health = self.health.get(&service);
                let retry_at = health.and_then(|h| h.retry_at);
                let retry_seconds = retry_at.map_or(0, |end| {
                    end.saturating_duration_since(now).as_secs_f64().ceil() as u64
                });
                let status = match health {
                    None => "unchecked",
                    Some(h) if retry_seconds > 0 && h.limited => "limited",
                    Some(_) if retry_seconds > 0 => "cooling",
                    Some(_) if retry_at.is_some() => "recovering",
                    Some(_) => "ready",
                };
                let weight = if sum > 0.0
                    && prefs.strategy == OnlineStrategy::Smart
                    && prefs.services.contains(&service)
                {
                    self.score(service, now) * 100.0 / sum
                } else {
                    0.0
                };
                ServiceStatus {
                    service,
                    status,
                    retry_seconds,
                    weight,
                    latency_ms: health
                        .and_then(|h| h.latency_ms)
                        .map(|ms| ms.round() as u64),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FreeService::*;

    #[test]
    fn priority_honors_order_skips_busy_and_recovers_after_retry_after() {
        let mut router = Router::default();
        let prefs = OnlineTranslation {
            strategy: OnlineStrategy::Priority,
            services: vec![Lara, Microsoft],
        };
        let now = Instant::now();
        assert_eq!(router.choose(&prefs, &[], now), Some(Lara));
        assert_eq!(router.choose(&prefs, &[Lara], now), Some(Microsoft));
        router.record(Lara, Err(Failure::RateLimited(240)), Duration::ZERO, now);
        assert_eq!(
            router.choose(&prefs, &[], now + Duration::from_secs(239)),
            Some(Microsoft)
        );
        let later = now + Duration::from_secs(241);
        assert_eq!(router.choose(&prefs, &[], later), Some(Lara));
        assert_eq!(
            router
                .statuses(&prefs, later)
                .iter()
                .find(|s| s.service == Lara)
                .unwrap()
                .status,
            "recovering"
        );
        router.record(Lara, Ok(()), Duration::from_millis(100), later);
        assert_eq!(
            router
                .statuses(&prefs, later)
                .iter()
                .find(|s| s.service == Lara)
                .unwrap()
                .status,
            "ready"
        );
    }

    #[test]
    fn smart_distribution_rewards_speed_and_never_uses_a_disabled_or_cooling_service() {
        let mut router = Router::default();
        let prefs = OnlineTranslation {
            strategy: OnlineStrategy::Smart,
            services: vec![Google, Volcengine, Bilibili],
        };
        let now = Instant::now();
        router.record(Google, Ok(()), Duration::from_millis(300), now);
        router.record(Volcengine, Ok(()), Duration::from_millis(900), now);
        router.record(Bilibili, Err(Failure::Unavailable), Duration::ZERO, now);
        let mut google = 0;
        for _ in 0..100 {
            match router.choose(&prefs, &[], now) {
                Some(Google) => google += 1,
                Some(Volcengine) => {}
                other => panic!("unexpected selection {other:?}"),
            }
        }
        assert!((72..=78).contains(&google));
        let rows = router.statuses(&prefs, now);
        assert!((rows.iter().map(|r| r.weight).sum::<f64>() - 100.0).abs() < 0.01);
        assert!(rows
            .iter()
            .filter(|r| !matches!(r.service, Google | Volcengine))
            .all(|r| r.weight == 0.0));
    }
}
