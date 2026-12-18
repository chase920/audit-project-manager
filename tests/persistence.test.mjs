import test from "node:test";
import assert from "node:assert/strict";
import {
  loadActiveProjectId,
  loadProjects,
  loadTheme,
  removeStoredValue,
  setStoredValue,
} from "../src/lib/persistence.mjs";

class MemoryStorage {
  #values = new Map();

  getItem(key) {
    return this.#values.has(key) ? this.#values.get(key) : null;
  }

  setItem(key, value) {
    this.#values.set(key, String(value));
  }

  removeItem(key) {
    this.#values.delete(key);
  }
}

const project = { id: "project-1", name: "示例审计项目", updated: "2026/12/18" };

test("loads only supported theme values", () => {
  const storage = new MemoryStorage();
  storage.setItem("apm-theme", "graphite");
  assert.equal(loadTheme(storage), "graphite");
  storage.setItem("apm-theme", "system");
  assert.equal(loadTheme(storage), "light");
});

test("loads a valid project list without changing its data", () => {
  const storage = new MemoryStorage();
  storage.setItem("apm-projects", JSON.stringify([project]));
  assert.deepEqual(loadProjects(storage), [project]);
});

test("preserves malformed project JSON before falling back to an empty list", () => {
  const storage = new MemoryStorage();
  storage.setItem("apm-projects", "{not-json");
  assert.deepEqual(loadProjects(storage), []);
  assert.equal(storage.getItem("apm-projects-recovery"), "{not-json");
});

test("preserves structurally invalid project data instead of partially accepting it", () => {
  const storage = new MemoryStorage();
  const invalid = JSON.stringify([project, { id: 2, name: null, updated: [] }]);
  storage.setItem("apm-projects", invalid);
  assert.deepEqual(loadProjects(storage), []);
  assert.equal(storage.getItem("apm-projects-recovery"), invalid);
});

test("ignores an active project id that is not present in the project list", () => {
  const storage = new MemoryStorage();
  storage.setItem("apm-active-project", "missing");
  assert.equal(loadActiveProjectId(storage, [project]), null);
  storage.setItem("apm-active-project", project.id);
  assert.equal(loadActiveProjectId(storage, [project]), project.id);
});

test("handles unavailable storage methods without throwing", () => {
  const denied = {
    getItem() { throw new Error("blocked"); },
    setItem() { throw new Error("blocked"); },
    removeItem() { throw new Error("blocked"); },
  };
  assert.equal(loadTheme(denied), "light");
  assert.deepEqual(loadProjects(denied), []);
  assert.equal(loadActiveProjectId(denied, [project]), null);
  assert.doesNotThrow(() => setStoredValue(denied, "key", "value"));
  assert.doesNotThrow(() => removeStoredValue(denied, "key"));
});
