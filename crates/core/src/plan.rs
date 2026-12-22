/// Subscription plans and their limits. Enforced by the API on create/update
/// and (later) clamped by the scheduler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Free,
    Pro,
    Team,
}

impl Plan {
    /// Unknown values fall back to Free (the most restrictive plan).
    pub fn parse(s: &str) -> Plan {
        match s {
            "pro" => Plan::Pro,
            "team" => Plan::Team,
            _ => Plan::Free,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Plan::Free => "free",
            Plan::Pro => "pro",
            Plan::Team => "team",
        }
    }

    pub fn max_monitors(self) -> i64 {
        match self {
            Plan::Free => 5,
            Plan::Pro => 50,
            Plan::Team => 250,
        }
    }

    /// Shortest allowed check interval, in seconds.
    pub fn min_interval_s(self) -> i32 {
        match self {
            Plan::Free => 300,
            Plan::Pro => 60,
            Plan::Team => 30,
        }
    }

    /// How long raw check history is kept (used by the retention job in step 5).
    pub fn history_days(self) -> i32 {
        match self {
            Plan::Free => 7,
            Plan::Pro => 90,
            Plan::Team => 365,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_plan_is_free() {
        assert_eq!(Plan::parse("enterprise"), Plan::Free);
        assert_eq!(Plan::parse("pro"), Plan::Pro);
    }

    #[test]
    fn paid_plans_are_strictly_better() {
        assert!(Plan::Pro.max_monitors() > Plan::Free.max_monitors());
        assert!(Plan::Team.min_interval_s() < Plan::Pro.min_interval_s());
        assert!(Plan::Pro.min_interval_s() < Plan::Free.min_interval_s());
    }
}
