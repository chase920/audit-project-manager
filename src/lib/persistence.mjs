const THEMES = new Set(["light", "dark", "graphite"]);
const RECOVERY_KEY = "apm-projects-recovery";

export function getStorage() {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function readStoredValue(storage, key) {
  if (!storage) return null;
  try {
    return storage.getItem(key);
  } catch {
    return null;
  }
}

function preserveInvalidValue(storage, key, raw) {
  if (!storage || raw === null) return;
  try {
    if (storage.getItem(key) === null) storage.setItem(key, raw);
  } catch {
    // Recovery is best-effort; corrupt storage must never block application startup.
  }
}

function isProject(value) {
  return value !== null
    && typeof value === "object"
    && typeof value.id === "string"
    && value.id.trim().length > 0
    && typeof value.name === "string"
    && value.name.trim().length > 0
    && value.name.length <= 80
    && typeof value.updated === "string";
}

export function loadTheme(storage) {
  const theme = readStoredValue(storage, "apm-theme");
  return THEMES.has(theme) ? theme : "light";
}

export function loadProjects(storage) {
  const raw = readStoredValue(storage, "apm-projects");
  if (raw === null) return [];
  try {
    const value = JSON.parse(raw);
    if (!Array.isArray(value) || !value.every(isProject)) {
      preserveInvalidValue(storage, RECOVERY_KEY, raw);
      return [];
    }
    return value;
  } catch {
    preserveInvalidValue(storage, RECOVERY_KEY, raw);
    return [];
  }
}

export function loadActiveProjectId(storage, projects) {
  const activeId = readStoredValue(storage, "apm-active-project");
  return typeof activeId === "string" && projects.some((project) => project.id === activeId)
    ? activeId
    : null;
}

export function setStoredValue(storage, key, value) {
  if (!storage) return;
  try {
    storage.setItem(key, value);
  } catch {
    // Storage quota and browser privacy restrictions are non-fatal.
  }
}

export function removeStoredValue(storage, key) {
  if (!storage) return;
  try {
    storage.removeItem(key);
  } catch {
    // Storage may be unavailable or read-only.
  }
}
