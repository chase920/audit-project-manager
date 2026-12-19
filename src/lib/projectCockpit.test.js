import test from "node:test";
import assert from "node:assert/strict";
import { getProjectProgress, getProjectStage, PROJECT_TASKS } from "./projectCockpit.js";

test("project cockpit starts with all tasks open", () => {
  assert.deepEqual(getProjectProgress(), { total: 7, completed: 0, percent: 0 });
  assert.equal(getProjectStage(), "尚未启动");
});

test("project cockpit counts only explicitly completed known tasks", () => {
  const progress = getProjectProgress({ init: true, plan: true, unknown: true, collect: false });
  assert.deepEqual(progress, { total: 7, completed: 2, percent: 29 });
  assert.equal(getProjectStage({ init: true }), "进行中");
});

test("project cockpit reaches 100 percent only when every task is complete", () => {
  const checklist = Object.fromEntries(PROJECT_TASKS.map(task => [task.id, true]));
  assert.deepEqual(getProjectProgress(checklist), { total: 7, completed: 7, percent: 100 });
  assert.equal(getProjectStage(checklist), "已完成");
});
