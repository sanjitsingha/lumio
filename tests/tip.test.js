import { describe, expect, it } from "vitest";
import { placeTip } from "../src/utils/tip";

const room = { left: 0, top: 100, right: 400, bottom: 300 };
const size = { width: 80, height: 24 };

describe("placeTip", () => {
  it("goes below the pointer and to its right", () => {
    expect(placeTip({ x: 50, y: 150 }, size, room)).toEqual({ x: 62, y: 168 });
  });
  it("goes above it where there is no room below", () => {
    expect(placeTip({ x: 50, y: 280 }, size, room)).toEqual({ x: 62, y: 248 });
  });
  it("stays inside its room", () => {
    expect(placeTip({ x: 395, y: 150 }, size, room).x).toBe(316);
    expect(placeTip({ x: -50, y: 150 }, size, room).x).toBe(4);
    expect(placeTip({ x: 50, y: 110 }, { width: 80, height: 200 }, room).y).toBe(104);
  });
});
