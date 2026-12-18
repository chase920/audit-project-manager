export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export function getStorage(): StorageLike | null;
export function loadTheme(storage: StorageLike | null): "light" | "dark" | "graphite";
export function loadProjects(storage: StorageLike | null): Array<{ id: string; name: string; updated: string }>;
export function loadActiveProjectId(
  storage: StorageLike | null,
  projects: Array<{ id: string; name: string; updated: string }>,
): string | null;
export function setStoredValue(storage: StorageLike | null, key: string, value: string): void;
export function removeStoredValue(storage: StorageLike | null, key: string): void;
