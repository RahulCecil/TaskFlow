use chrono::{DateTime, Utc};

use crate::models::{ScoreBreakdown, Task, WeightsConfig};

pub fn score_task(
    task: &Task,
    total_duration_mins: i32,
    weights: &WeightsConfig,
    now: DateTime<Utc>,
) -> ScoreBreakdown {
    let clamped_u = (task.urgency.clamp(1, 10) - 1) as f64;
    let c_urgency = 1.0 - (clamped_u / 9.0);

    let d_ref = (weights.congestion_minutes.max(1)) as f64;
    let d_i = (task.duration_minutes.max(0)) as f64;
    let c_duration = d_i / (d_i + d_ref);

    let c_importance = match task.importance.as_str() {
        "high" => 0.0,
        "low" => 1.0,
        _ => 0.5,
    };

    let (c_deadline, is_deadline_critical) = match task
        .deadline
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
    {
        Some(deadline_utc) => {
            let delta_mins = (deadline_utc - now).num_seconds() as f64 / 60.0;
            let slack_mins = delta_mins - (task.duration_minutes as f64);
            let buffer = weights.critical_buffer_mins as f64;
            if slack_mins <= buffer {
                (0.0, true)
            } else {
                let excess = (slack_mins - buffer).max(0.0);
                let c = 1.0 - (-excess / weights.deadline_tau_mins).exp();
                (c.clamp(0.0, 1.0), false)
            }
        }
        None => (weights.no_deadline_coord.clamp(0.0, 1.0), false),
    };

    let age_mins = DateTime::parse_from_rfc3339(&task.created_at)
        .map(|dt| ((now - dt.with_timezone(&Utc)).num_seconds() as f64 / 60.0).max(0.0))
        .unwrap_or(0.0);
    let c_age = (-age_mins / weights.age_tau_mins).exp().clamp(0.0, 1.0);

    let is_congestion_stretched = total_duration_mins > weights.congestion_minutes
        && task.duration_minutes > 90
        && task.urgency < 8
        && !is_deadline_critical;

    let eff_w_duration = if is_congestion_stretched {
        (weights.w_duration * 1.25).min(1.0)
    } else {
        weights.w_duration
    };

    let pull_urgency = weights.w_urgency * c_urgency;
    let pull_duration = eff_w_duration * c_duration;
    let pull_deadline = weights.w_deadline * c_deadline;
    let pull_importance = weights.w_importance * c_importance;
    let pull_age = weights.w_age * c_age;

    let radial_distance = (pull_urgency.powi(2)
        + pull_duration.powi(2)
        + pull_deadline.powi(2)
        + pull_importance.powi(2)
        + pull_age.powi(2))
    .sqrt();

    ScoreBreakdown {
        c_urgency,
        c_duration,
        c_deadline,
        c_importance,
        c_age,
        pull_urgency,
        pull_duration,
        pull_deadline,
        pull_importance,
        pull_age,
        radial_distance,
        is_congestion_stretched,
        is_deadline_critical,
    }
}

pub fn build_ordered_queue(
    mut tasks: Vec<Task>,
    weights: &WeightsConfig,
    now: DateTime<Utc>,
) -> Vec<Task> {
    let duration: i32 = tasks.iter().map(|t| t.duration_minutes).sum();
    for task in &mut tasks {
        task.breakdown = Some(score_task(task, duration, weights, now));
    }
    let mut critical = Vec::new();
    let mut manual = Vec::new();
    let mut dynamic = Vec::new();
    for task in tasks {
        if task
            .breakdown
            .as_ref()
            .is_some_and(|b| b.is_deadline_critical)
        {
            critical.push(task);
        } else if task.manual_position.is_some() {
            manual.push(task);
        } else {
            dynamic.push(task);
        }
    }
    let arrival = |a: &Task, b: &Task| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id))
    };
    critical.sort_by(|a, b| {
        let a_deadline = DateTime::parse_from_rfc3339(
            a.deadline.as_deref().expect("critical task has a deadline"),
        )
        .expect("critical deadline is valid");
        let b_deadline = DateTime::parse_from_rfc3339(
            b.deadline.as_deref().expect("critical task has a deadline"),
        )
        .expect("critical deadline is valid");
        a_deadline.cmp(&b_deadline).then_with(|| arrival(a, b))
    });
    manual.sort_by(|a, b| {
        a.manual_position
            .cmp(&b.manual_position)
            .then_with(|| arrival(a, b))
    });
    dynamic.sort_by(|a, b| {
        a.breakdown
            .as_ref()
            .expect("score assigned")
            .radial_distance
            .total_cmp(&b.breakdown.as_ref().expect("score assigned").radial_distance)
            .then_with(|| arrival(a, b))
    });
    let critical_count = critical.len();
    let mut result = critical;
    result.extend(dynamic);
    for task in manual {
        let index = (task.manual_position.expect("manual position exists") - 1).max(0) as usize;
        result.insert(index.max(critical_count).min(result.len()), task);
    }
    for (index, task) in result.iter_mut().enumerate() {
        task.is_top3_locked = index < 3;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn task(id: &str, urgency: i32) -> Task {
        Task {
            id: id.into(),
            title: id.into(),
            duration_minutes: 60,
            urgency,
            importance: "medium".into(),
            deadline: None,
            comments: String::new(),
            tags: Vec::new(),
            created_at: format!("2025-01-01T00:00:0{id}Z"),
            status: "active".into(),
            is_top3_locked: false,
            manual_position: None,
            breakdown: None,
        }
    }
    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2025, 1, 1, 12, 0, 0).unwrap()
    }

    #[test]
    fn urgency_duration_and_importance_shrink_radial_distance() {
        let w = WeightsConfig::default();
        let base = task("1", 5);
        let base_r = score_task(&base, 120, &w, now()).radial_distance;
        let mut urgent = task("1", 9);
        urgent.duration_minutes = 60;
        assert!(score_task(&urgent, 120, &w, now()).radial_distance < base_r);
        let mut short = task("1", 5);
        short.duration_minutes = 30;
        assert!(score_task(&short, 120, &w, now()).radial_distance < base_r);
        let mut high = task("1", 5);
        high.importance = "high".into();
        let mut low = task("1", 5);
        low.importance = "low".into();
        assert!(
            score_task(&high, 120, &w, now()).radial_distance
                < score_task(&low, 120, &w, now()).radial_distance
        );
    }

    #[test]
    fn approaching_deadline_pulls_inward_and_sets_critical_at_buffer() {
        let w = WeightsConfig::default();
        let mut t = task("1", 5);
        t.duration_minutes = 100;
        t.deadline = Some("2025-01-01T14:40:00Z".into());
        let critical = score_task(&t, 120, &w, now());
        assert!(critical.is_deadline_critical);
        assert_eq!(critical.c_deadline, 0.0);
        t.deadline = Some("2025-01-01T14:41:00Z".into());
        let near = score_task(&t, 120, &w, now());
        assert!(!near.is_deadline_critical);
        assert!(near.c_deadline > 0.0 && near.c_deadline < 0.01);
        t.deadline = Some("2025-01-01T16:00:00Z".into());
        let later = score_task(&t, 120, &w, now());
        assert!(later.c_deadline > near.c_deadline);
    }

    #[test]
    fn no_deadline_sits_at_equilibrium_between_imminent_and_far_deadlines() {
        let w = WeightsConfig::default();
        let mut t = task("1", 5);
        t.duration_minutes = 100;
        let none = score_task(&t, 120, &w, now());
        assert_eq!(none.c_deadline, w.no_deadline_coord);
        t.deadline = Some("2025-01-01T15:00:00Z".into());
        let imminent = score_task(&t, 120, &w, now());
        t.deadline = Some("2025-01-03T12:00:00Z".into());
        let far = score_task(&t, 120, &w, now());
        assert!(imminent.radial_distance < none.radial_distance);
        assert!(none.radial_distance < far.radial_distance);
    }

    #[test]
    fn older_tasks_have_smaller_age_coordinate_and_radial_distance() {
        let w = WeightsConfig::default();
        let recent = task("1", 5);
        let mut old = task("1", 5);
        old.created_at = "2024-12-01T00:00:00Z".into();
        let recent_b = score_task(&recent, 120, &w, now());
        let old_b = score_task(&old, 120, &w, now());
        assert!(old_b.c_age < recent_b.c_age);
        assert!(old_b.radial_distance < recent_b.radial_distance);
    }

    #[test]
    fn congestion_stretches_duration_pull_only_when_all_conditions_hold() {
        let w = WeightsConfig::default();
        let mut t = task("1", 5);
        t.duration_minutes = 100;
        let stretched = score_task(&t, 481, &w, now());
        assert!(stretched.is_congestion_stretched);
        assert!((stretched.pull_duration - 0.45 * stretched.c_duration).abs() < 1e-12);
        assert!(!score_task(&t, 120, &w, now()).is_congestion_stretched);
        t.urgency = 8;
        assert!(!score_task(&t, 481, &w, now()).is_congestion_stretched);
    }

    #[test]
    fn zero_weight_collapses_axis_pull() {
        let mut w = WeightsConfig::default();
        w.w_importance = 0.0;
        let mut t = task("1", 5);
        t.importance = "low".into();
        assert_eq!(score_task(&t, 120, &w, now()).pull_importance, 0.0);
    }

    #[test]
    fn critical_deadlines_preempt_pins_and_are_ordered_by_instant() {
        let mut pinned = task("1", 10);
        pinned.manual_position = Some(1);
        let mut later = task("2", 5);
        later.deadline = Some("2025-01-01T13:00:00Z".into());
        let mut earlier = task("3", 5);
        earlier.deadline = Some("2025-01-01T13:30:00+01:00".into());
        let queue = build_ordered_queue(
            vec![pinned, later, earlier],
            &WeightsConfig::default(),
            now(),
        );
        assert_eq!(
            queue.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["3", "2", "1"]
        );
    }

    #[test]
    fn importance_orders_queue_for_otherwise_similar_tasks() {
        let w = WeightsConfig::default();
        let mut high = task("1", 5);
        high.importance = "high".into();
        let mut low = task("2", 5);
        low.importance = "low".into();
        let queue = build_ordered_queue(vec![low, high], &w, now());
        assert_eq!(
            queue.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["1", "2"]
        );
    }

    #[test]
    fn unpinned_tasks_follow_score_order_ignoring_previous_top3_flags() {
        let mut a = task("1", 1);
        let mut b = task("2", 2);
        a.is_top3_locked = true;
        b.is_top3_locked = true;
        let queue = build_ordered_queue(
            vec![task("4", 10), b, task("3", 9), a],
            &WeightsConfig::default(),
            now(),
        );
        assert_eq!(
            queue.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["4", "3", "2", "1"]
        );
        assert_eq!(
            queue.iter().map(|t| t.is_top3_locked).collect::<Vec<_>>(),
            vec![true, true, true, false]
        );
    }
}
