import test from "node:test";
import assert from "node:assert/strict";
import { fromRegistryRecord, mergeRegistryProjects, resolveActiveProjectId } from "./projectRegistry.js";

const record = overrides => ({
  id: "project-1",
  name: "审计项目",
  folderPath: "C:/audit/project-1",
  auditPeriod: "2026年度",
  dialect: "MySQL",
  tags: ["重点"],
  createdAt: "100",
  updatedAt: "200",
  ...overrides,
});

test("registry records map all persisted project fields", () => {
  const project = fromRegistryRecord(record());
  assert.equal(project.id, "project-1");
  assert.equal(project.name, "审计项目");
  assert.equal(project.folderPath, "C:/audit/project-1");
  assert.equal(project.auditPeriod, "2026年度");
  assert.equal(project.dialect, "MySQL");
  assert.deepEqual(project.tags, ["重点"]);
});

test("registry mapping retains local cockpit and fact-number state", () => {
  const cached = { id: "project-1", nextFactNumber: 8, checklist: { init: true } };
  const project = fromRegistryRecord(record(), cached);
  assert.equal(project.nextFactNumber, 8);
  assert.deepEqual(project.checklist, { init: true });
});

test("registry mapping tolerates malformed optional tags and timestamp", () => {
  const project = fromRegistryRecord(record({ tags: null, updatedAt: "invalid" }));
  assert.deepEqual(project.tags, []);
  assert.equal(project.updated, "invalid");
});

test("registry data takes precedence while local-only projects remain available", () => {
  const cached = [
    { id: "project-1", name: "旧名称", checklist: { init: true } },
    { id: "legacy", name: "尚未登记的旧项目" },
  ];
  const merged = mergeRegistryProjects([record({ name: "数据库名称" })], cached);
  assert.equal(merged.length, 2);
  assert.equal(merged[0].name, "数据库名称");
  assert.deepEqual(merged[0].checklist, { init: true });
  assert.equal(merged[1].id, "legacy");
});

test("registry merge does not duplicate registered project IDs", () => {
  const merged = mergeRegistryProjects([record()], [
    { id: "project-1", name: "cached duplicate" },
    { id: "legacy", name: "legacy" },
  ]);
  assert.deepEqual(merged.map(project => project.id), ["project-1", "legacy"]);
});

test("persisted checklist overrides stale cached cockpit progress", () => {
  const cached = [{ id: "project-1", checklist: { init: true, plan: true } }];
  const merged = mergeRegistryProjects(
    [record({ checklist: { init: false } })],
    cached,
  );
  assert.deepEqual(merged[0].checklist, { init: false });
});

test("empty registry checklist falls back to legacy cached progress for migration", () => {
  const merged = mergeRegistryProjects(
    [record({ checklist: {} })],
    [{ id: "project-1", checklist: { init: true } }],
  );
  assert.deepEqual(merged[0].checklist, { init: true });
});

test("active project recovery prefers a valid SQLite selection", () => {
  const records = [record(), record({ id: "project-2", name: "第二项目" })];
  const projects = mergeRegistryProjects(records, []);
  assert.equal(resolveActiveProjectId("project-2", "project-1", records, projects), "project-2");
});

test("active project recovery falls back to a valid cached selection", () => {
  const records = [record()];
  const projects = mergeRegistryProjects(records, []);
  assert.equal(resolveActiveProjectId("missing", "project-1", records, projects), "project-1");
});

test("active project recovery selects most recently opened project when no selection exists", () => {
  const records = [record(), record({ id: "project-2" })];
  const projects = mergeRegistryProjects(records, []);
  assert.equal(resolveActiveProjectId(null, null, records, projects), "project-1");
});

test("active project recovery returns null for an empty workspace", () => {
  assert.equal(resolveActiveProjectId(null, null, [], []), null);
});
