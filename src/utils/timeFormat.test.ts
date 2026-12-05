import { describe, expect, it } from "vitest";
import { formatDuration, parseDuration, relativeDeadline } from "./timeFormat";

describe("time formatting", () => {
  it("uses unambiguous 24-hour duration strings", () => {
    expect(formatDuration(90)).toBe("01:30");
    expect(formatDuration(1500)).toBe("25:00");
    expect(parseDuration("01:30")).toBe(90);
    expect(parseDuration("01:60")).toBeNull();
    expect(parseDuration("00:00")).toBeNull();
  });
  it("shows future and overdue deadlines", () => {
    expect(relativeDeadline("2025-01-01T02:15:00Z", Date.parse("2025-01-01T00:00:00Z"))).toBe("in 2h 15m");
    expect(relativeDeadline("2025-01-01T00:00:00Z", Date.parse("2025-01-01T00:00:00Z"))).toBe("OVERDUE");
  });
});
