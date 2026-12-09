import { describe, expect, it } from "vitest";
import { daysInQueue, formatCreatedDate, formatDuration, formatTotalDuration, parseDuration, relativeDeadline } from "./timeFormat";

describe("time formatting", () => {
  it("uses unambiguous 24-hour duration strings", () => {
    expect(formatDuration(90)).toBe("01:30");
    expect(formatDuration(1500)).toBe("25:00");
    expect(parseDuration("01:30")).toBe(90);
    expect(parseDuration("01:60")).toBeNull();
    expect(parseDuration("00:00")).toBeNull();
  });
  it("formats totals as days, hours and minutes", () => {
    expect(formatTotalDuration(1575)).toBe("1d 02h 15m");
    expect(formatTotalDuration(135)).toBe("02h 15m");
    expect(formatTotalDuration(0)).toBe("00h 00m");
  });
  it("shows future and overdue deadlines", () => {
    expect(relativeDeadline("2025-01-01T02:15:00Z", Date.parse("2025-01-01T00:00:00Z"))).toBe("in 2h 15m");
    expect(relativeDeadline("2025-01-03T04:05:00Z", Date.parse("2025-01-01T00:00:00Z"))).toBe("in 2d 04h 05m");
    expect(relativeDeadline("2025-01-01T00:00:00Z", Date.parse("2025-01-01T00:00:00Z"))).toBe("OVERDUE");
  });
  it("computes days in queue and formats created date", () => {
    expect(daysInQueue("2025-01-01T00:00:00Z", Date.parse("2025-01-04T12:00:00Z"))).toBe(3);
    expect(daysInQueue("2025-01-05T00:00:00Z", Date.parse("2025-01-04T00:00:00Z"))).toBe(0);
    expect(formatCreatedDate("invalid")).toBe("Unknown");
  });
});
