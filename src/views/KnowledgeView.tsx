import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { BookOpen, DatabaseBackup, ShieldCheck } from "lucide-react";
import { useApp } from "../app/AppContext";

type Backup = { backupId: string; backupPath: string; manifestSha256: string; fileCount: number; totalBytes: number };
const SECTIONS = ["备份与恢复", "决策记录", "知识变更日志", "侧车与交接"] as const;

export default function KnowledgeView() {
  const app = useApp();
  const [section, setSection] = useState<(typeof SECTIONS)[number]>("备份与恢复");
  const [busy, setBusy] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [backupDestination, setBackupDestination] = useState("");
  const [backupPath, setBackupPath] = useState("");
  const [restoreDestination, setRestoreDestination] = useState("");
  const [backup, setBackup] = useState<Backup | null>(null);

  const notify = (message: string) => app.setNotice(message);
  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    app.setNotice("");
    try { await task(); } catch (error) { app.setNotice(String(error)); } finally { setBusy(false); }
  };

  const createBackup = () => run(async () => {
    if (!app.active?.folderPath) throw new Error("请先选择项目。");
    const result = await invoke<Backup>("create_project_backup", { projectPath: app.active.folderPath, destinationPath: backupDestination });
    setBackup(result);
    setBackupPath(result.backupPath);
    notify("备份已创建，请继续执行完整性校验。");
  });

  const verifyBackup = () => run(async () => {
    const result = await invoke<Backup>("verify_project_backup", { backupPath });
    setBackup(result);
    notify("备份完整性校验通过。");
  });

  const restoreBackup = () => run(async () => {
    const result = await invoke<{ destinationPath: string; restoredFiles: number }>("restore_project_backup", {
      backupPath, destinationPath: restoreDestination,
    });
    notify("恢复完成：" + result.destinationPath + "（" + result.restoredFiles + " 个文件）。");
  });

  return <>
    <section className="list-pane" aria-label="知识库分区">
      <div className="list-head"><h2>知识库与备份</h2><p className="caption" style={{ margin: "4px 0 0" }}>决策记录 · 变更日志 · 备份恢复</p></div>
      <div className="list-scroll">
        <div className="wb-list">{SECTIONS.map(item => <button type="button" key={item} className={"nav-item " + (section === item ? "active" : "")} onClick={() => setSection(item)}>
          {item === "备份与恢复" ? <DatabaseBackup size={15} /> : <BookOpen size={15} />}
          <span>{item}</span>
        </button>)}</div>
        <p className="list-empty" style={{ marginTop: 16 }}>备份按 SHA-256 逐文件校验；恢复仅写入新目录，绝不覆盖现有项目。</p>
      </div>
    </section>

    <main className="content" aria-label="知识库与备份内容">
      <div className="content-inner">
        <div className="page-head">
          <div><h1>{section}</h1><p>本地优先保存，所有操作留痕；危险操作需二次确认。</p></div>
        </div>

        {section === "备份与恢复" && <section className="panel">
          <div className="panel-title"><h3>项目备份与恢复（恢复到新目录）</h3><span>本地文件 · SHA-256 校验</span></div>
          <label className="field-label">新备份目录路径</label>
          <input className="wb-field" value={backupDestination} onChange={e => setBackupDestination(e.target.value)} placeholder="新备份目录路径" />
          <button type="button" className="btn btn-primary" disabled={busy || !backupDestination.trim() || !app.active?.folderPath} onClick={createBackup}>创建备份</button>

          <label className="field-label">备份目录路径</label>
          <input className="wb-field" value={backupPath} onChange={e => setBackupPath(e.target.value)} placeholder="备份目录路径" />
          <button type="button" className="btn btn-secondary" disabled={busy || !backupPath.trim()} onClick={verifyBackup}>校验备份</button>

          <label className="field-label">恢复到新项目目录（必须不存在）</label>
          <input className="wb-field" value={restoreDestination} onChange={e => setRestoreDestination(e.target.value)} placeholder="恢复到新项目目录（必须不存在）" />
          <button type="button" className="btn btn-danger" disabled={busy || !backupPath.trim() || !restoreDestination.trim()} onClick={restoreBackup}>校验并恢复</button>

          {backup && <p className="caption" style={{ display: "flex", gap: 6, alignItems: "center" }}><ShieldCheck size={14} />备份 {backup.backupId} · {backup.fileCount} 个文件 · SHA-256 {backup.manifestSha256.slice(0, 16)}…</p>}
        </section>}

        {section === "决策记录" && <section className="panel">
          <div className="panel-title"><h3>决策记录（00_知识库/decisions/）</h3><span>Append-only</span></div>
          <p className="caption">记录产品与技术选型（Q1–Q12、D1–D4）的选项、结论与依据。当前仓库已落地 <code>docs/adr/D1-sql-boundary.md</code>；可通过项目文件夹直接维护 Markdown 决策文档，并与业务对象互链。</p>
          <div className="inline-row">
            <input value={searchQuery} onChange={e => setSearchQuery(e.target.value)} placeholder="筛选决策记录关键词" />
            <button type="button" className="btn btn-secondary" onClick={() => notify("决策记录随项目文件夹本地维护，可在外部编辑器打开 " + (app.active?.folderPath || "项目目录") + "/00_知识库/decisions/")}>查看本地路径</button>
          </div>
        </section>}

        {section === "知识变更日志" && <section className="panel">
          <div className="panel-title"><h3>知识变更日志（log.md）</h3><span>Append-only 时间线</span></div>
          <p className="caption">记录知识编译、链接修订与版本漂移复核。每条变更可互链到对应业务对象；日志只追加，不修改历史条目。</p>
        </section>}

        {section === "侧车与交接" && <section className="panel">
          <div className="panel-title"><h3>侧车元数据导出（00_知识库/sidecars/）</h3><span>单向只读视图</span></div>
          <p className="caption">从 <code>.audit/project.db</code> 单向导出每个对象的 <code>*.meta.md</code> 侧车文件，含版本、SHA-256、七类语义出链与反向链接；不改动原始资料，主库仍为唯一权威。</p>
          <button type="button" className="btn btn-primary" disabled={!app.active?.folderPath} onClick={() => void app.exportSidecars()}>导出侧车元数据</button>
          {app.sidecarReceipt && <div className="report-export-receipt"><b>侧车元数据已导出</b>
            <small>目录：{app.sidecarReceipt.directory}</small>
            <small>对象 {app.sidecarReceipt.objectCount} · 链接 {app.sidecarReceipt.linkCount} · 文件 {app.sidecarReceipt.fileCount}</small>
            {app.sidecarReceipt.warnings.length > 0 && <small>提示：{app.sidecarReceipt.warnings.join("；")}</small>}
          </div>}
          <p className="caption" style={{ display: "flex", gap: 6, alignItems: "center" }}><ShieldCheck size={14} />面向复核人的只读离线证据包请从「项目成果」选中条目后导出；所有交接材料均不加密、需现场管控。</p>
        </section>}
      </div>
    </main>
  </>;
}
