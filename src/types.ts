export type Importance = "high" | "medium" | "low";
export type TagFilterMode = "and" | "or";

export interface ScoreBreakdown {
  c_urgency: number;
  c_duration: number;
  c_deadline: number;
  c_importance: number;
  c_age: number;
  pull_urgency: number;
  pull_duration: number;
  pull_deadline: number;
  pull_importance: number;
  pull_age: number;
  radial_distance: number;
  is_congestion_stretched: boolean;
  is_deadline_critical: boolean;
}

export interface Task {
  id: string;
  title: string;
  duration_minutes: number;
  urgency: number;
  importance: Importance;
  deadline: string | null;
  comments: string;
  tags: string[];
  created_at: string;
  completed_at: string | null;
  status: string;
  is_top3_locked: boolean;
  manual_position: number | null;
  breakdown: ScoreBreakdown | null;
}

export interface WeightsConfig {
  w_urgency: number;
  w_duration: number;
  w_deadline: number;
  w_importance: number;
  w_age?: number;
  no_deadline_coord?: number;
  deadline_tau_mins?: number;
  age_tau_mins?: number;
  congestion_minutes: number;
  critical_buffer_mins: number;
}

export interface QueueResponse {
  tasks: Task[];
  total_count: number;
  total_duration_mins: number;
}
