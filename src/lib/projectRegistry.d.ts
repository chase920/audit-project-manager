export type RegistryProjectRecord = {
  id: string;
  name: string;
  folderPath: string;
  auditPeriod?: string | null;
  dialect: string;
  tags: string[];
  createdAt: string;
  updatedAt: string;
  checklist?: Record<string, boolean>;
};
export type CachedProject = {
  id: string;
  name: string;
  updated: string;
  folderPath?: string;
  auditPeriod?: string;
  dialect?: string;
  tags?: string[];
  nextFactNumber?: number;
  checklist?: Record<string, boolean>;
};
export function fromRegistryRecord(record: RegistryProjectRecord, cachedProject?: CachedProject): CachedProject;
export function mergeRegistryProjects(records: RegistryProjectRecord[], cachedProjects: CachedProject[]): CachedProject[];

export function resolveActiveProjectId(
  persistedActiveId: string | null,
  cachedActiveId: string | null,
  records: RegistryProjectRecord[],
  projects: CachedProject[],
): string | null;
