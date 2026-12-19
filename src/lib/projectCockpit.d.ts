export type ProjectTask = { id: string; title: string; description: string };
export const PROJECT_TASKS: readonly ProjectTask[];
export function getProjectProgress(checklist?: Record<string, boolean>): { total: number; completed: number; percent: number };
export function getProjectStage(checklist?: Record<string, boolean>): "尚未启动" | "进行中" | "已完成";
