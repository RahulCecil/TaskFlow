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
            completed_at: None,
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
        // now() is 12:00Z; duration 100m + critical_buffer_mins 180m = 280m -> 16:40Z
        t.deadline = Some("2025-01-01T16:40:00Z".into());
        let critical = score_task(&t, 120, &w, now());
        assert!(critical.is_deadline_critical);
        assert_eq!(critical.c_deadline, 0.0);
        t.deadline = Some("2025-01-01T16:41:00Z".into());
        let near = score_task(&t, 120, &w, now());
        assert!(!near.is_deadline_critical);
        assert!(near.c_deadline > 0.0 && near.c_deadline < 0.01);
        t.deadline = Some("2025-01-01T18:00:00Z".into());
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

    #[test]
    fn stress_test_50_tasks_over_time() {
        struct Rng(u64);
        impl Rng {
            fn next(&mut self) -> u64 {
                self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
                let mut z = self.0;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
                z ^ (z >> 31)
            }
            fn pick<T: Copy>(&mut self, slice: &[T]) -> T {
                slice[(self.next() as usize) % slice.len()]
            }
        }

        let start = now();
        let weights = WeightsConfig::default();
        let mut rng = Rng(20261208);

        let durations = [5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240];
        let urgencies = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let importances = ["high", "medium", "low"];
        let deadline_hours: [Option<i64>; 8] = [
            Some(4),
            Some(8),
            Some(16),
            Some(24),
            Some(48),
            Some(72),
            Some(120),
            None,
        ];

        let mut tasks: Vec<Task> = (1..=50)
            .map(|i| {
                let dur = rng.pick(&durations);
                let urg = rng.pick(&urgencies);
                let imp = rng.pick(&importances);
                let dl = rng.pick(&deadline_hours).map(|h| start + chrono::Duration::hours(h));
                let created = start - chrono::Duration::minutes((rng.next() % 1440) as i64);
                let mut t = task(&format!("task-{:02}", i), urg);
                t.duration_minutes = dur;
                t.importance = imp.to_string();
                t.deadline = dl.map(|d| d.to_rfc3339());
                t.created_at = created.to_rfc3339();
                t
            })
            .collect();

        let total_workload_mins: i32 = tasks.iter().map(|t| t.duration_minutes).sum();
        let total_with_deadline = tasks.iter().filter(|t| t.deadline.is_some()).count();

        let mut sim_now = start;
        let mut completed = Vec::with_capacity(50);
        let mut deadlines_met = 0usize;
        let mut deadlines_missed = 0usize;
        let mut critical_triggers = 0usize;
        let mut congestion_stretches = 0usize;

        while !tasks.is_empty() {
            let mut queue = build_ordered_queue(tasks, &weights, sim_now);
            let next_task = queue.remove(0);
            tasks = queue;

            let bd = next_task.breakdown.as_ref().unwrap();
            if bd.is_deadline_critical {
                critical_triggers += 1;
            }
            if bd.is_congestion_stretched {
                congestion_stretches += 1;
            }

            sim_now += chrono::Duration::minutes(next_task.duration_minutes as i64);

            if let Some(dl_str) = &next_task.deadline {
                let dl = DateTime::parse_from_rfc3339(dl_str)
                    .unwrap()
                    .with_timezone(&Utc);
                if sim_now <= dl {
                    deadlines_met += 1;
                } else {
                    deadlines_missed += 1;
                }
            }

            completed.push((
                completed.len() + 1,
                next_task.id,
                next_task.duration_minutes,
                next_task.urgency,
                next_task.importance,
                next_task.deadline.is_some(),
                bd.is_deadline_critical,
                bd.is_congestion_stretched,
            ));
        }

        assert_eq!(completed.len(), 50, "All 50 tasks must be completed");

        println!("\n=== 50-Task Math Engine Stress Test ===");
        println!(
            "Total workload: {} mins ({:.1} hrs) | Tasks with deadlines: {}/50",
            total_workload_mins,
            total_workload_mins as f64 / 60.0,
            total_with_deadline
        );
        println!(
            "Deadlines met: {}/{} | Missed: {} | Critical triggers: {} | Congestion stretches: {}",
            deadlines_met,
            total_with_deadline,
            deadlines_missed,
            critical_triggers,
            congestion_stretches
        );

        println!("\n--- Quintile Breakdown (10 tasks per bucket) ---");
        for q in 0..5 {
            let slice = &completed[q * 10..(q + 1) * 10];
            let quick = slice.iter().filter(|t| t.2 <= 30).count();
            let med = slice.iter().filter(|t| t.2 > 30 && t.2 <= 90).count();
            let large = slice.iter().filter(|t| t.2 > 90).count();
            let avg_urg: f64 = slice.iter().map(|t| t.3 as f64).sum::<f64>() / 10.0;
            let high_imp = slice.iter().filter(|t| t.4 == "high").count();
            println!(
                "Q{} (tasks {:02}..={:02}): quick(<=30m)={}, med(31-90m)={}, large(>90m)={}, avg_urg={:.1}, high_imp={}",
                q + 1,
                q * 10 + 1,
                (q + 1) * 10,
                quick,
                med,
                large,
                avg_urg,
                high_imp
            );
        }

        let q1_quick = completed[0..10].iter().filter(|t| t.2 <= 30).count();
        assert!(
            q1_quick >= 2,
            "Expected at least 2 quick wins in first 10 tasks, got {}",
            q1_quick
        );
    }

    #[test]
    fn compare_math_engine_vs_edf_on_overloaded_and_feasible_workloads() {
        struct Rng(u64);
        impl Rng {
            fn next(&mut self) -> u64 {
                self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
                let mut z = self.0;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
                z ^ (z >> 31)
            }
            fn pick<T: Copy>(&mut self, slice: &[T]) -> T {
                slice[(self.next() as usize) % slice.len()]
            }
        }

        fn run_sim(mut tasks: Vec<Task>, start: DateTime<Utc>, use_edf: bool) -> (usize, usize) {
            let weights = WeightsConfig::default();
            let mut sim_now = start;
            let mut met = 0usize;
            let mut missed = 0usize;
            while !tasks.is_empty() {
                let next_task = if use_edf {
                    // Pure EDF oracle: earliest deadline first, then no-deadline
                    tasks.sort_by(|a, b| match (&a.deadline, &b.deadline) {
                        (Some(da), Some(db)) => da.cmp(db),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => a.duration_minutes.cmp(&b.duration_minutes),
                    });
                    tasks.remove(0)
                } else {
                    let mut q = build_ordered_queue(tasks, &weights, sim_now);
                    let t = q.remove(0);
                    tasks = q;
                    t
                };
                sim_now += chrono::Duration::minutes(next_task.duration_minutes as i64);
                if let Some(dl_str) = &next_task.deadline {
                    let dl = DateTime::parse_from_rfc3339(dl_str)
                        .unwrap()
                        .with_timezone(&Utc);
                    if sim_now <= dl {
                        met += 1;
                    } else {
                        missed += 1;
                    }
                }
            }
            (met, missed)
        }

        let start = now();
        let durations = [5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240];
        let urgencies = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let importances = ["high", "medium", "low"];

        // 1. Exact same overloaded dataset as stress_test_50_tasks_over_time
        let mut rng1 = Rng(20261208);
        let dl_overloaded: [Option<i64>; 8] = [
            Some(4), Some(8), Some(16), Some(24), Some(48), Some(72), Some(120), None,
        ];
        let overloaded: Vec<Task> = (1..=50)
            .map(|i| {
                let dur = rng1.pick(&durations);
                let urg = rng1.pick(&urgencies);
                let imp = rng1.pick(&importances);
                let dl = rng1.pick(&dl_overloaded).map(|h| start + chrono::Duration::hours(h));
                let created = start - chrono::Duration::minutes((rng1.next() % 1440) as i64);
                let mut t = task(&format!("ov-{:02}", i), urg);
                t.duration_minutes = dur;
                t.importance = imp.to_string();
                t.deadline = dl.map(|d| d.to_rfc3339());
                t.created_at = created.to_rfc3339();
                t
            })
            .collect();

        let (tf_ov_met, tf_ov_miss) = run_sim(overloaded.clone(), start, false);
        let (edf_ov_met, edf_ov_miss) = run_sim(overloaded, start, true);

        // 2. Feasible dataset (~80% utilization): 50 tasks (~60h total), deadlines spread 8h..90h
        //    such that cumulative work due by any deadline fits within ~80% of available time.
        let mut rng2 = Rng(20261209);
        let mut feasible: Vec<Task> = (1..=50)
            .map(|i| {
                let dur = rng2.pick(&durations);
                let urg = rng2.pick(&urgencies);
                let imp = rng2.pick(&importances);
                let created = start - chrono::Duration::minutes((rng2.next() % 1440) as i64);
                let mut t = task(&format!("fe-{:02}", i), urg);
                t.duration_minutes = dur;
                t.importance = imp.to_string();
                t.created_at = created.to_rfc3339();
                t
            })
            .collect();
        // Assign feasible deadlines to ~70% of tasks based on shuffled cumulative work + 25% slack
        let mut cum_mins = 0i64;
        for (idx, t) in feasible.iter_mut().enumerate() {
            cum_mins += t.duration_minutes as i64;
            if idx % 10 < 7 {
                let slack_mins = (cum_mins as f64 * 0.25) as i64 + 120;
                t.deadline = Some((start + chrono::Duration::minutes(cum_mins + slack_mins)).to_rfc3339());
            }
        }

        let (tf_fe_met, tf_fe_miss) = run_sim(feasible.clone(), start, false);
        let (edf_fe_met, edf_fe_miss) = run_sim(feasible, start, true);

        println!("\n=== Math Engine vs EDF Oracle ===");
        println!("Overloaded (50 tasks, 60.1h, tight 4h-120h deadlines):");
        println!("  TaskFlow: met={}, missed={}", tf_ov_met, tf_ov_miss);
        println!("  EDF:      met={}, missed={}", edf_ov_met, edf_ov_miss);
        println!("Feasible (50 tasks, 25% slack + 2h buffer):");
        println!("  TaskFlow: met={}, missed={}", tf_fe_met, tf_fe_miss);
        println!("  EDF:      met={}, missed={}", edf_fe_met, edf_fe_miss);
    }

    #[test]
    fn benchmark_realistic_50_tasks_tuning() {
        struct Rng(u64);
        impl Rng {
            fn next(&mut self) -> u64 {
                self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
                let mut z = self.0;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
                z ^ (z >> 31)
            }
            fn pick<T: Copy>(&mut self, slice: &[T]) -> T {
                slice[(self.next() as usize) % slice.len()]
            }
        }

        // Realistic weighted duration distribution:
        // ~40% quick wins (5-30m), ~40% medium (45-90m), ~20% large deep work (120-180m)
        let durations = [
            5, 10, 15, 15, 20, 25, 30, 30, // 8 quick
            45, 45, 60, 60, 60, 90, 90, 90, // 8 medium
            120, 120, 150, 180,             // 4 large
        ];
        let urgencies = [1, 2, 3, 4, 5, 5, 6, 7, 8, 9, 10];
        let importances = ["high", "high", "medium", "medium", "medium", "low"];

        let start = now();
        let mut rng = Rng(424242);

        let mut tasks: Vec<Task> = (1..=50)
            .map(|i| {
                let dur = rng.pick(&durations);
                let urg = rng.pick(&urgencies);
                let imp = rng.pick(&importances);
                // Staggered creation over past 4 days
                let created = start - chrono::Duration::minutes((rng.next() % (4 * 1440)) as i64);
                let mut t = task(&format!("real-{:02}", i), urg);
                t.duration_minutes = dur;
                t.importance = imp.to_string();
                t.created_at = created.to_rfc3339();
                t
            })
            .collect();

        // Assign realistic, feasible deadlines to ~56% of tasks (28 tasks):
        // High-importance tasks more likely to have deadlines; ~44% have no deadline.
        // Deadlines are placed with ~30% slack + 90m buffer over cumulative deadline work
        // (so EDF can meet 100%, while leaving room for non-deadline quick wins).
        let mut cum_dl_mins = 0i64;
        for (idx, t) in tasks.iter_mut().enumerate() {
            let has_dl = match t.importance.as_str() {
                "high" => idx % 4 != 0,   // 75%
                "medium" => idx % 2 == 0, // 50%
                _ => idx % 5 == 0,        // 20%
            };
            if has_dl {
                cum_dl_mins += t.duration_minutes as i64;
                let slack = (cum_dl_mins as f64 * 0.35) as i64 + 120;
                t.deadline = Some((start + chrono::Duration::minutes(cum_dl_mins + slack)).to_rfc3339());
            }
        }

        let total_mins: i32 = tasks.iter().map(|t| t.duration_minutes).sum();
        let total_dl = tasks.iter().filter(|t| t.deadline.is_some()).count();
        println!(
            "\n=== Realistic 50-Task Dataset: {} mins ({:.1}h), {}/50 with deadlines ===",
            total_mins,
            total_mins as f64 / 60.0,
            total_dl
        );

        let eval = |label: &str, cfg: &WeightsConfig, use_edf: bool| {
            let mut rem = tasks.clone();
            let mut sim_now = start;
            let mut met = 0usize;
            let mut missed = 0usize;
            let mut q1_quick = 0usize;
            let mut q1_large = 0usize;
            let mut step = 0usize;
            while !rem.is_empty() {
                let next_task = if use_edf {
                    rem.sort_by(|a, b| match (&a.deadline, &b.deadline) {
                        (Some(da), Some(db)) => da.cmp(db),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => a.duration_minutes.cmp(&b.duration_minutes),
                    });
                    rem.remove(0)
                } else {
                    let mut q = build_ordered_queue(rem, cfg, sim_now);
                    let t = q.remove(0);
                    rem = q;
                    t
                };
                if step < 10 {
                    if next_task.duration_minutes <= 30 {
                        q1_quick += 1;
                    } else if next_task.duration_minutes > 90 {
                        q1_large += 1;
                    }
                }
                step += 1;
                sim_now += chrono::Duration::minutes(next_task.duration_minutes as i64);
                if let Some(dl_str) = &next_task.deadline {
                    let dl = DateTime::parse_from_rfc3339(dl_str)
                        .unwrap()
                        .with_timezone(&Utc);
                    if sim_now <= dl {
                        met += 1;
                    } else {
                        missed += 1;
                    }
                }
            }
            println!(
                "  {:<32} | met={:2}/{:2} missed={:2} | Q1: quick={}, large={}",
                label, met, total_dl, missed, q1_quick, q1_large
            );
        };

        eval("EDF Oracle", &WeightsConfig::default(), true);
        eval("Baseline (w_dl=0.24,tau=720,buf=60)", &WeightsConfig::default(), false);

        let tune_a = WeightsConfig {
            w_deadline: 0.36,
            deadline_tau_mins: 420.0,
            critical_buffer_mins: 120,
            ..WeightsConfig::default()
        };
        eval("Tune A (w_dl=0.36,tau=420,buf=120)", &tune_a, false);

        let tune_b = WeightsConfig {
            w_deadline: 0.42,
            deadline_tau_mins: 360.0,
            critical_buffer_mins: 180,
            ..WeightsConfig::default()
        };
        eval("Tune B (w_dl=0.42,tau=360,buf=180)", &tune_b, false);

        let tune_c = WeightsConfig {
            w_deadline: 0.38,
            deadline_tau_mins: 480.0,
            critical_buffer_mins: 120,
            ..WeightsConfig::default()
        };
        eval("Tune C (w_dl=0.38,tau=480,buf=120)", &tune_c, false);
    }
}
