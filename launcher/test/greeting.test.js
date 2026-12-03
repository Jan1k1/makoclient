import assert from "node:assert/strict";
import test from "node:test";

import { greeting, partOfDay } from "../greeting.js";

test("the part of the day follows the hour", () => {
  assert.equal(partOfDay(0), "evening");
  assert.equal(partOfDay(4), "evening");
  assert.equal(partOfDay(5), "morning");
  assert.equal(partOfDay(11), "morning");
  assert.equal(partOfDay(12), "afternoon");
  assert.equal(partOfDay(17), "afternoon");
  assert.equal(partOfDay(18), "evening");
  assert.equal(partOfDay(23), "evening");
});

test("the greeting names the player when there is a name", () => {
  assert.equal(greeting(9, "Steve_42"), "Good morning, Steve_42");
  assert.equal(greeting(14, "  Alex "), "Good afternoon, Alex");
});

test("the greeting stays neutral without a name", () => {
  assert.equal(greeting(20, null), "Good evening");
  assert.equal(greeting(20, ""), "Good evening");
  assert.equal(greeting(8, "   "), "Good morning");
});
