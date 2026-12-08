import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { TagFilterMode, Task } from "../types";
import TaskQueueTable from "./TaskQueueTable";

function task(title: string, tags: string[]): Task {
  return {
    id: title, title, tags, duration_minutes: 30, urgency: 5, importance: "medium",
    deadline: null, comments: "", created_at: "2025-01-01T00:00:00Z", completed_at: null,
    status: "active", is_top3_locked: false, manual_position: null, breakdown: null,
  };
}

const tasks = [task("Both", ["work", "home"]), task("Work only", ["work"]), task("Neither", [])];

function renderQueue(activeTags: string[], tagFilterMode: TagFilterMode) {
  return renderToStaticMarkup(<TaskQueueTable tasks={tasks} activeTags={activeTags} tagFilterMode={tagFilterMode}
    knownTags={[]} now={Date.parse("2025-01-01T00:00:00Z")} onReorder={() => {}} onAction={() => {}}
    onImportance={() => {}} onUpdate={() => {}} />);
}

describe("tag filtering", () => {
  it("matches all tags in AND mode and any tag in OR mode", () => {
    const and = renderQueue(["work", "home"], "and");
    expect(and).toContain("Both");
    expect(and).not.toContain("Work only");
    expect(and).not.toContain("Neither");

    const or = renderQueue(["work", "home"], "or");
    expect(or).toContain("Both");
    expect(or).toContain("Work only");
    expect(or).not.toContain("Neither");
  });

  it("shows all tasks without selected tags and reports no matches", () => {
    for (const mode of ["and", "or"] as const) {
      expect(renderQueue([], mode)).toContain("Neither");
      expect(renderQueue(["missing"], mode)).toContain("No tasks match the selected tags.");
      expect(renderQueue(["work"], mode)).toContain("Work only");
    }
  });
});
