import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertTriangle, ArrowDownToLine, FolderKanban, FolderOpen, GitCompareArrows, LayoutDashboard, Link2Off, Plus, ShieldCheck } from "lucide-react";
import { getProjectProgress, getProjectStage, PROJECT_TASKS } from "../lib/projectCockpit.js";
import { useApp } from "../app/AppContext";
import type { ProjectHealth, QualityViewName } from "../app/AppContext";
import Dropdown, { toOptions } from "../components/Dropdown";

const ICON = 16;
const STROKE = 1.75;

export default function OverviewView() {
  const app = useApp();
  const { active, projects, profile, query } = app;
  const [health, setHealth] = useState<ProjectHealth | null>(null);

  useEffect(() => {
    const projectPath = active?.folderPath;
    if (!projectPath) { setHealth(null); return; }
    let cancelled = false;
    invoke<ProjectHealth>("get_project_health", { projectPath })
      .then(value => { if (!cancelled) setHealth(value); })
      .catch(() => { if (!cancelled) setHealth(null); });
    return () => { cancelled = true; };
  }, [active?.folderPath, app.activeModule]);

  const openQuality = (view: QualityViewName) => {
    app.setQualityFocus(view);
    app.setActiveModule("map");
  };
  const cockpitProgress = active ? getProjectProgress(active.checklist) : { total: PROJECT_TASKS.length, completed: 0, percent: 0 };
  const openTasks = projects.reduce((sum, project) => sum + getProjectProgress(project.checklist).total - getProjectProgress(project.checklist).completed, 0);
  const linkedFolders = projects.filter(project => Boolean(project.folderPath)).length;
  const scheduledProjects = projects.filter(project => Boolean(project.auditPeriod?.trim())).length;

  const driftWarn = Boolean(health && health.versionDriftCount > 0);
  const brokenWarn = Boolean(health && health.brokenOrphanCount > 0);
  const contradictionDanger = Boolean(health && health.unresolvedContradictionCount > 0);

  return <>
    <section className="list-pane" aria-label="项目列表栏">
      <div className="list-head">
        <h2>项目列表</h2>
        <div className="filter-row">
          <button type="button" className="btn btn-primary" onClick={() => app.setShowCreate(true)}><Plus size={ICON} strokeWidth={STROKE} />新建项目</button>
          <button type="button" className="btn btn-secondary" onClick={() => void app.openProject()}><FolderOpen size={ICON} strokeWidth={STROKE} />打开项目</button>
        </div>
      </div>
      <div className="list-scroll">
        {projects.length === 0 ? <p className="list-empty">还没有项目。创建一个项目以开始建立证据链。</p> :
          <div className="wb-list">{projects.map(p => <button type="button" key={p.id}
            className={"list-item " + (p.id === app.activeId ? "active" : "")}
            onClick={() => app.setActiveId(p.id)}>
            <span className="li-icon"><FolderKanban size={ICON} strokeWidth={STROKE} /></span>
            <span><span className="li-title">{p.name}</span><span className="li-meta">{p.updated} · {p.folderPath ? "已关联目录" : "未关联目录"}</span></span>
          </button>)}</div>}
      </div>
    </section>

    <main className="content" aria-label="总览内容">
      <div className="content-inner">
        <div className="page-head">
          <div>
            <h1>{active ? active.name : "让审计工作，有序可循。"}</h1>
            <p>{active ? "项目工作空间已选中。按模块组织资料、检查过程与证据链。" : "集中管理项目资料、检查过程与审计证据，建立清晰、可追溯的工作脉络。"}</p>
          </div>
          <div className="page-actions">
            {active && <button type="button" className="btn btn-secondary" disabled={app.exportingFact} onClick={() => void app.exportFactConfirmation()}>
              {app.exportingFact ? "正在生成…" : "导出事实确认书（Word）"}
            </button>}
            {active && <button type="button" className="btn btn-ghost" onClick={() => app.setActiveId(null)}>返回总览</button>}
          </div>
        </div>

        {active ? <>
          <section className="card">
            <div className="panel-title">
              <h3>项目驾驶舱</h3>
              <span className={"stage-pill " + (cockpitProgress.percent === 100 ? "stage-done" : cockpitProgress.completed ? "stage-active" : "stage-idle")}>{getProjectStage(active.checklist)}</span>
            </div>
            <p className="caption cockpit-caption">以项目阶段任务跟踪审计进度；勾选状态由项目成员手动维护。</p>
            <div className="cockpit-hero">
              <div className="cockpit-primary">
                <span className="cockpit-primary-label"><ShieldCheck size={ICON} strokeWidth={STROKE} />阶段任务完成</span>
                <div className="cockpit-primary-value">{cockpitProgress.completed}<small>/ {cockpitProgress.total} 项 · {cockpitProgress.percent}%</small></div>
                <div className="bar" role="progressbar" aria-valuenow={cockpitProgress.percent} aria-valuemin={0} aria-valuemax={100} aria-label="阶段任务完成进度"><i style={{ width: cockpitProgress.percent + "%" }} /></div>
              </div>
              <dl className="cockpit-facts">
                <div className="cockpit-fact"><dt>审计期间</dt><dd>{active.auditPeriod || "待设置"}</dd></div>
                <div className="cockpit-fact"><dt>SQL 方言</dt><dd>{active.dialect || "标准 SQL"}</dd></div>
                <div className="cockpit-fact"><dt>事实确认书下一编号</dt><dd>WE-{profile.employeeNo || "员工号"}-{String(profile.nextFactNumber || 1).padStart(4, "0")}</dd></div>
              </dl>
            </div>
            <div className="cockpit-divider" />
            <div className="cockpit-panels">
              <div className="card-sub">
                <div className="panel-title"><h3>审计阶段任务</h3><span>{cockpitProgress.completed} 项已完成</span></div>
                <div className="cockpit-tasks">
                  {PROJECT_TASKS.map(task => {
                    const done = Boolean(active.checklist?.[task.id]);
                    return <button type="button" key={task.id} className={"cockpit-task " + (done ? "task-complete" : "")} aria-pressed={done} onClick={() => { void app.toggleStageTask(active, task.id, done); }}>
                      <span className="task-check">{done ? "✓" : ""}</span>
                      <span className="task-copy"><b>{task.title}</b><small>{task.description}</small></span>
                      <span className="task-state">{done ? "已完成" : "待完成"}</span>
                    </button>;
                  })}
                </div>
              </div>
              <div className="card-sub">
                <div className="panel-title"><h3>项目基本信息</h3></div>
                <dl className="kv">
                  <dt>项目文件夹</dt><dd>{active.folderPath || "未关联"}</dd>
                  <dt>审计员</dt><dd>{profile.name || "尚未填写个人资料"}</dd>
                  <dt>员工号</dt><dd>{profile.employeeNo || "—"}</dd>
                  <dt>项目标签</dt><dd>{(active.tags || []).join("、") || "暂无标签"}</dd>
                  <dt>最近更新</dt><dd>{active.updated}</dd>
                </dl>
                <button type="button" className="btn btn-secondary" onClick={() => { app.setProfileDraft(profile); app.setShowProfile(true); }}>维护审计员资料</button>
              </div>
            </div>
          </section>

          <section className="card health-card">
            <div className="panel-title">
              <h3>证据链健康度</h3>
              <span className="caption">基于 v9 链接版本绑定实时计算 · 点击指标直达质检视图</span>
            </div>
            <div className="health-strip">
              <button type="button" className="metric health-metric" onClick={() => openQuality("版本漂移")}>
                <div className="label"><ShieldCheck size={ICON} strokeWidth={STROKE} />证据链完整率</div>
                <div className="value">{health ? health.evidenceCompleteness.toFixed(1) + "%" : "—"}</div>
                <div className="hint">{health ? `${health.deliverableComplete} / ${health.deliverableTotal} 条成果满足四条判定` : "关联目录后计算"}</div>
                <div className={`health-state ${health ? (health.evidenceCompleteness >= 100 ? "ok" : "warn") : ""}`}>{health ? (health.evidenceCompleteness >= 100 ? "✓ 全部满足" : "▲ 存在待补齐") : "· 待计算"}</div>
              </button>
              <button type="button" className={"metric health-metric " + (driftWarn ? "health-warn" : "")} onClick={() => openQuality("版本漂移")}>
                <div className="label"><GitCompareArrows size={ICON} strokeWidth={STROKE} />版本漂移数</div>
                <div className="value">{health ? health.versionDriftCount : "—"}</div>
                <div className="hint">{health ? `${health.boundLinkCount} / ${health.totalLinkCount} 条链接已绑定版本` : "上游改版自动标黄"}</div>
                <div className={`health-state ${health ? (driftWarn ? "warn" : "ok") : ""}`}>{health ? (driftWarn ? "▲ 需复核版本" : "✓ 无漂移") : "· 待计算"}</div>
              </button>
              <button type="button" className={"metric health-metric " + (brokenWarn ? "health-warn" : "")} onClick={() => openQuality("断链")}>
                <div className="label"><Link2Off size={ICON} strokeWidth={STROKE} />断链 / 孤立资料数</div>
                <div className="value">{health ? health.brokenOrphanCount : "—"}</div>
                <div className="hint">{health ? `断链 ${health.brokenLinkCount} · 孤立资料 ${health.orphanAssetCount}` : "进入文件地图质检"}</div>
                <div className={`health-state ${health ? (brokenWarn ? "warn" : "ok") : ""}`}>{health ? (brokenWarn ? "▲ 需修复链接" : "✓ 无断链") : "· 待计算"}</div>
              </button>
              <button type="button" className={"metric health-metric " + (contradictionDanger ? "health-danger" : "")} onClick={() => openQuality("未决矛盾")}>
                <div className="label"><AlertTriangle size={ICON} strokeWidth={STROKE} />未决矛盾数</div>
                <div className="value">{health ? health.unresolvedContradictionCount : "—"}</div>
                <div className="hint">出具成果前须清零</div>
                <div className={`health-state ${health ? (contradictionDanger ? "danger" : "ok") : ""}`}>{health ? (contradictionDanger ? "✕ 须清零" : "✓ 已清零") : "· 待计算"}</div>
              </button>
            </div>
          </section>

          <h3 className="section-title">项目基础设置 <span className="caption">方言与标签仅保存在本机</span></h3>
          <section className="panel">
            <div className="form-grid">
              <label>SQL 脚本方言
                <Dropdown value={active.dialect || "标准 SQL"} options={toOptions(app.SQL_DIALECTS)} ariaLabel="SQL 脚本方言"
                  onChange={value => app.setProjects(items => items.map(p => p.id === active.id ? { ...p, dialect: value } : p))} />
              </label>
              <label>项目标签（逗号分隔）
                <input value={(active.tags || []).join(", ")} placeholder="收入审计, 重点关注, 待复核"
                  onChange={e => app.setProjects(items => items.map(p => p.id === active.id ? { ...p, tags: e.target.value.split(/[，,]/).map(t => t.trim()).filter(Boolean) } : p))} />
              </label>
            </div>
            <div className="tag-cloud">{(active.tags || []).map((tag, i) => <span className={"tag tag-" + (i % 6)} key={tag}>{tag}</span>)}</div>
          </section>
        </> : <>
          <div className="health-strip">
            <div className="metric"><div className="label"><LayoutDashboard size={ICON} strokeWidth={STROKE} />项目总数</div><div className="value">{projects.length}</div><div className="hint">本机已登记项目</div></div>
            <div className="metric"><div className="label"><FolderOpen size={ICON} strokeWidth={STROKE} />已关联项目文件夹</div><div className="value">{linkedFolders}</div><div className="hint">已配置本地工作目录</div></div>
            <div className="metric"><div className="label"><ArrowDownToLine size={ICON} strokeWidth={STROKE} />待完成阶段任务</div><div className="value">{openTasks}</div><div className="hint">按项目驾驶舱任务清单统计</div></div>
            <div className="metric"><div className="label"><FolderKanban size={ICON} strokeWidth={STROKE} />已设置审计期间</div><div className="value">{scheduledProjects}</div><div className="hint">已填写审计时间范围的项目</div></div>
          </div>
          <h3 className="section-title">最近项目 <span className="caption">按更新时间排列</span></h3>
          {projects.length === 0 ? <div className="empty-state">
            <div className="empty-illustration"><FolderKanban size={28} strokeWidth={STROKE} /><span><Plus size={14} strokeWidth={STROKE} /></span></div>
            <h3>从一个审计项目开始</h3>
            <p>创建项目后，即可逐步建立调阅资料、SQL 脚本、检查日志和证据链。</p>
            <button type="button" className="btn btn-secondary" onClick={() => app.setShowCreate(true)}><Plus size={ICON} strokeWidth={STROKE} />新建项目</button>
          </div> : <div className="wb-list">{projects.filter(p => p.name.toLowerCase().includes(query.toLowerCase())).map(p => <button key={p.id} type="button" className="project-row" onClick={() => app.setActiveId(p.id)}>
            <div className="project-row-icon"><FolderKanban size={ICON + 2} strokeWidth={STROKE} /></div>
            <span><b>{p.name}</b><small>本地项目 · 创建于 {p.updated}</small></span>
            <ArrowDownToLine size={ICON} strokeWidth={STROKE} />
          </button>)}</div>}
        </>}
      </div>
    </main>
  </>;
}
