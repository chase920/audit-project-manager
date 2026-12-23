import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import AnomalyWorkbench from "./workbenches/AnomalyWorkbench";
import DeliverableWorkbench from "./workbenches/DeliverableWorkbench";
import SqlWorkbench from "./workbenches/SqlWorkbench";
import type { Notify } from "./workbenches/types";

type SearchHit = { id: string; entityType: string; title: string; snippet: string; relativePath: string };
type Backup = { backupId: string; backupPath: string; manifestSha256: string; fileCount: number; totalBytes: number };

export default function IntegratedWorkbenches({ projectPath }: { projectPath: string }) {
  const [tab, setTab] = useState("anomaly");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [backupDestination, setBackupDestination] = useState("");
  const [backupPath, setBackupPath] = useState("");
  const [restoreDestination, setRestoreDestination] = useState("");
  const [backup, setBackup] = useState<Backup | null>(null);

  const notify: Notify = message => setNotice(message);
  const run = async (task: () => Promise<void>) => {
    setBusy(true);
    setNotice("");
    try { await task(); } catch (error) { setNotice(String(error)); } finally { setBusy(false); }
  };

  const search = () => run(async () => {
    await invoke<number>("rebuild_project_search_index", { projectPath });
    setHits(await invoke<SearchHit[]>("search_project", { projectPath, query: searchQuery, limit: 50 }));
    notify("索引已更新，显示匹配结果。");
  });

  const createBackup = () => run(async () => {
    const result = await invoke<Backup>("create_project_backup", { projectPath, destinationPath: backupDestination });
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

  return <section className="wb-section">
    <header className="wb-header"><h2>跨模块业务工作台</h2><p>异常事项、SQL 版本、全文检索、成果草稿与备份恢复</p></header>
    <nav className="wb-tabs">
      {(["anomaly", "sql", "search", "deliverable", "backup"] as const).map((key, index) =>
        <button key={key} className={tab === key ? "wb-button wb-tab-active" : "wb-button"} onClick={() => setTab(key)}>
          {["异常事项", "SQL 版本", "全文检索", "成果草稿", "备份恢复"][index]}
        </button>)}
    </nav>
    {tab === "anomaly" && <AnomalyWorkbench projectPath={projectPath} busy={busy} run={run} notify={notify} />}
    {tab === "sql" && <SqlWorkbench projectPath={projectPath} busy={busy} run={run} notify={notify} />}
    {tab === "search" && <div className="wb-panel">
      <b>项目全文检索</b>
      <input className="wb-field" value={searchQuery} onChange={e => setSearchQuery(e.target.value)} placeholder="输入资料、日志、异常或成果关键词" />
      <button className="wb-button" disabled={busy || !searchQuery.trim()} onClick={search}>重建索引并搜索</button>
      {hits.map(hit => <article key={hit.id} className="wb-hit"><b>{hit.title}</b><small>{hit.entityType} · {hit.relativePath}</small><p>{hit.snippet}</p></article>)}
    </div>}
    {tab === "deliverable" && <DeliverableWorkbench projectPath={projectPath} busy={busy} run={run} notify={notify} />}
    {tab === "backup" && <div className="wb-panel">
      <b>项目备份与恢复（恢复到新目录）</b>
      <input className="wb-field" value={backupDestination} onChange={e => setBackupDestination(e.target.value)} placeholder="新备份目录路径" />
      <button className="wb-button" disabled={busy || !backupDestination.trim()} onClick={createBackup}>创建备份</button>
      <input className="wb-field" value={backupPath} onChange={e => setBackupPath(e.target.value)} placeholder="备份目录路径" />
      <button className="wb-button" disabled={busy || !backupPath.trim()} onClick={verifyBackup}>校验备份</button>
      <input className="wb-field" value={restoreDestination} onChange={e => setRestoreDestination(e.target.value)} placeholder="恢复到新项目目录（必须不存在）" />
      <button className="wb-button" disabled={busy || !backupPath.trim() || !restoreDestination.trim()} onClick={restoreBackup}>校验并恢复</button>
      {backup && <small>备份 {backup.backupId} · {backup.fileCount} 个文件 · SHA-256 {backup.manifestSha256.slice(0, 16)}…</small>}
    </div>}
    {notice && <p role="status" className="wb-notice">{notice}</p>}
  </section>;
}
