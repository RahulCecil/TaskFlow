use chrono::{DateTime, Utc};

use crate::models::{ScoreBreakdown, Task, WeightsConfig};

pub fn score_task(
    task: &Task,
    now: DateTime<Utc>,
    count: usize,
    duration: i32,
    effort: i32,
    w: &WeightsConfig,
) -> ScoreBreakdown {
    let urgency = task.urgency as f64 * 10.0;
    let duration_score = if count <= 1 {
        50.0
    } else {
        (1.0 - task.duration_minutes as f64 / duration.max(1) as f64) * 100.0
    };
    let effort_score = if count <= 1 {
        50.0
    } else {
        (1.0 - task.effort as f64 / effort.max(1) as f64) * 100.0
    };
    let (deadline_score, critical) = match task
        .deadline
        .as_ref()
        .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
    {
        Some(deadline) => {
            let minutes = (deadline.with_timezone(&Utc) - now).num_minutes();
            if minutes <= task.duration_minutes as i64 + w.critical_buffer_mins {
                (100.0, true)
            } else {
                (
                    100.0 * (-((minutes - task.duration_minutes as i64) as f64) / 720.0).exp(),
                    false,
                )
            }
        }
        None => (0.0, false),
    };
    let importance_score = match task.importance.as_str() {
        "high" => 100.0,
        "low" => 0.0,
        _ => 50.0,
    };
    let congestion = if duration > w.congestion_minutes
        && task.duration_minutes > 90
        && task.urgency < 8
        && !critical
    {
        -15.0
    } else {
        0.0
    };
    let urgency_pts = w.w_urgency * urgency;
    let duration_pts = w.w_duration * duration_score;
    let effort_pts = w.w_effort * effort_score;
    let deadline_pts = w.w_deadline * deadline_score;
    let importance_pts = w.w_importance * importance_score;
    ScoreBreakdown {
        urgency_pts,
        duration_pts,
        effort_pts,
        deadline_pts,
        importance_pts,
        congestion_adj: congestion,
        total_score: (urgency_pts + duration_pts + effort_pts + deadline_pts + importance_pts + congestion).max(0.0),
        is_deadline_critical: critical,
    }
}

pub fn build_ordered_queue(
    mut tasks: Vec<Task>,
    weights: &WeightsConfig,
    now: DateTime<Utc>,
) -> Vec<Task> {
    let count = tasks.len();
    let duration: i32 = tasks.iter().map(|t| t.duration_minutes).sum();
    let effort: i32 = tasks.iter().map(|t| t.effort).sum();
    for task in &mut tasks {
        task.breakdown = Some(score_task(task, now, count, duration, effort, weights));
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
        b.breakdown
            .as_ref()
            .expect("score assigned")
            .total_score
            .total_cmp(&a.breakdown.as_ref().expect("score assigned").total_score)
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
            effort: 5,
            urgency,
            importance: "medium".into(),
            deadline: None,
            comments: String::new(),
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
    fn single_task_and_congestion_scores() {
        let w = WeightsConfig::default();
        let mut t = task("1", 5);
        let b = score_task(&t, now(), 1, 60, 5, &w);
        assert_eq!(
            (b.urgency_pts, b.duration_pts, b.effort_pts, b.deadline_pts),
            (15.0, 15.0, 10.0, 0.0)
        );
        t.duration_minutes = 100;
        assert_eq!(score_task(&t, now(), 2, 481, 10, &w).congestion_adj, -15.0);
    }

    #[test]
    fn deadline_boundary_and_congestion_exemption() {
        let w = WeightsConfig::default();
        let mut t = task("1", 5);
        t.duration_minutes = 100;
        t.deadline = Some("2025-01-01T14:40:00Z".into());
        let critical = score_task(&t, now(), 2, 481, 10, &w);
        assert!(critical.is_deadline_critical);
        assert_eq!(critical.deadline_pts, 20.0);
        assert_eq!(critical.congestion_adj, 0.0);
        t.deadline = Some("2025-01-01T14:41:00Z".into());
        let not_critical = score_task(&t, now(), 2, 481, 10, &w);
        assert!(!not_critical.is_deadline_critical);
        assert!(not_critical.deadline_pts > 0.0 && not_critical.deadline_pts < 20.0);
        assert_eq!(not_critical.congestion_adj, -15.0);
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
    fn importance_raises_score_and_breaks_otherwise_equal_ties() {
        let w = WeightsConfig::default();
        let mut high = task("1", 5);
        high.importance = "high".into();
        let mut low = task("2", 5);
        low.importance = "low".into();
        let high_score = score_task(&high, now(), 2, 120, 10, &w);
        let low_score = score_task(&low, now(), 2, 120, 10, &w);
        assert_eq!(high_score.importance_pts - low_score.importance_pts, w.w_importance * 100.0);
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
