export const PROJECT_TASKS = Object.freeze([
  { id: "init", title: "项目立项与基础信息", description: "确认项目名称、审计期间、负责人和工作目录。" },
  { id: "plan", title: "审计方案与范围", description: "明确审计目标、范围、重点事项和实施计划。" },
  { id: "collect", title: "资料收集与登记", description: "收集业务资料、数据文件并建立资料目录。" },
  { id: "analyze", title: "数据分析与 SQL 检查", description: "选择 SQL 方言，执行数据核验和分析程序。" },
  { id: "issues", title: "疑点核实与沟通", description: "跟进异常事项，记录核实过程及沟通结论。" },
  { id: "evidence", title: "审计证据归档", description: "整理证据材料，建立发现与证据之间的关联。" },
  { id: "report", title: "报告编制与成果复核", description: "完成审计成果编制、复核和归档。" },
]);

export function getProjectProgress(checklist = {}) {
  const total = PROJECT_TASKS.length;
  const completed = PROJECT_TASKS.reduce((count, task) => count + (checklist?.[task.id] === true ? 1 : 0), 0);
  return { total, completed, percent: Math.round((completed / total) * 100) };
}

export function getProjectStage(checklist = {}) {
  const progress = getProjectProgress(checklist);
  if (progress.completed === 0) return "尚未启动";
  if (progress.completed === progress.total) return "已完成";
  return "进行中";
}
