export function fromRegistryRecord(record, cachedProject) {
  const timestamp = Number(record.updatedAt);
  const updated = Number.isFinite(timestamp)
    ? new Date(timestamp * 1000).toLocaleDateString("zh-CN")
    : String(record.updatedAt || "");

  return {
    id: record.id,
    name: record.name,
    updated,
    folderPath: record.folderPath,
    auditPeriod: record.auditPeriod || undefined,
    dialect: record.dialect,
    tags: Array.isArray(record.tags) ? [...record.tags] : [],
    nextFactNumber: cachedProject?.nextFactNumber,
    checklist: record.checklist && typeof record.checklist === "object"
      && Object.keys(record.checklist).length > 0
      ? { ...record.checklist }
      : cachedProject?.checklist,
  };
}

export function mergeRegistryProjects(records, cachedProjects) {
  const cachedById = new Map(cachedProjects.map(project => [project.id, project]));
  const registered = records.map(record =>
    fromRegistryRecord(record, cachedById.get(record.id)),
  );
  const registeredIds = new Set(registered.map(project => project.id));
  const legacy = cachedProjects.filter(project => !registeredIds.has(project.id));
  return [...registered, ...legacy];
}

export function resolveActiveProjectId(persistedActiveId, cachedActiveId, records, projects) {
  const projectIds = new Set(projects.map(project => project.id));
  if (persistedActiveId && projectIds.has(persistedActiveId)) return persistedActiveId;
  if (cachedActiveId && projectIds.has(cachedActiveId)) return cachedActiveId;
  return records[0]?.id || projects[0]?.id || null;
}
