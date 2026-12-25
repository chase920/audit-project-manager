import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Dropdown from "../components/Dropdown";
import type { Notify, RunTask, SqlDiff, SqlScript, SqlVersion, SqlVersionRecord } from "./types";

export default function SqlWorkbench({
  projectPath,
  busy,
  run,
  notify,
}: {
  projectPath: string;
  busy: boolean;
  run: RunTask;
  notify: Notify;
}) {
  const [scripts, setScripts] = useState<SqlScript[]>([]);
  const [scriptId, setScriptId] = useState("");
  const [versions, setVersions] = useState<SqlVersion[]>([]);
  const [fromVersion, setFromVersion] = useState("");
  const [toVersion, setToVersion] = useState("");
  const [restoreVersionId, setRestoreVersionId] = useState("");
  const [restoreNote, setRestoreNote] = useState("");
  const [diff, setDiff] = useState<SqlDiff | null>(null);
  const [bundle, setBundle] = useState("");

  useEffect(() => {
    let cancelled = false;
    invoke<SqlScript[]>("list_sql_scripts", { projectPath })
      .then(rows => { if (!cancelled) setScripts(rows); })
      .catch(error => { if (!cancelled) notify("读取 SQL 脚本失败：" + String(error)); });
    return () => { cancelled = true; };
  }, [projectPath, notify]);

  const loadVersions = (id: string) => run(async () => {
    setScriptId(id);
    setDiff(null);
    setBundle("");
    const rows = await invoke<SqlVersion[]>("list_sql_script_versions", { projectPath, scriptId: id });
    setVersions(rows);
    setFromVersion(rows[rows.length - 1]?.id || "");
    setToVersion(rows[0]?.id || "");
    setRestoreVersionId(rows[rows.length - 1]?.id || "");
  });

  const compareVersions = () => run(async () => {
    if (!scriptId || !fromVersion || !toVersion) throw new Error("请选择脚本及两个版本。");
    setDiff(await invoke<SqlDiff>("compare_sql_script_versions", {
      projectPath, scriptId, fromVersionId: fromVersion, toVersionId: toVersion,
    }));
  });

  const restoreVersion = () => run(async () => {
    if (!scriptId || !restoreVersionId) throw new Error("请选择要恢复的历史版本。");
    const created = await invoke<SqlVersionRecord>("restore_sql_script_version", {
      projectPath, scriptId, versionId: restoreVersionId, changeNote: restoreNote,
    });
    setRestoreNote("");
    const rows = await invoke<SqlVersion[]>("list_sql_script_versions", { projectPath, scriptId });
    setVersions(rows);
    setToVersion(created.id);
    setDiff(null);
    notify(`已恢复为 v${created.versionNo} 并生成新版本。`);
  });

  const exportBundle = () => run(async () => {
    if (!scriptId) throw new Error("请先选择脚本。");
    const payload = await invoke<string>("export_sql_script_bundle", { projectPath, scriptId });
    setBundle(payload);
    notify("SQL 脚本包（含版本、人工运行记录与 SHA-256 清单）已生成。");
  });

  return <div className="wb-panel">
    <b>SQL 脚本版本差异（仅静态内容比较，不执行 SQL）</b>
    <Dropdown className="wb-field" value={scriptId} ariaLabel="选择脚本"
      options={[{ value: "", label: "选择脚本" }, ...scripts.map(s => ({ value: s.id, label: s.title }))]}
      onChange={value => void loadVersions(value)} />
    <Dropdown className="wb-field" value={fromVersion} ariaLabel="较旧版本"
      options={[{ value: "", label: "较旧版本" }, ...versions.map(v => ({ value: v.id, label: `v${v.versionNo} · ${v.changeNote}` }))]}
      onChange={setFromVersion} />
    <Dropdown className="wb-field" value={toVersion} ariaLabel="较新版本"
      options={[{ value: "", label: "较新版本" }, ...versions.map(v => ({ value: v.id, label: `v${v.versionNo} · ${v.changeNote}` }))]}
      onChange={setToVersion} />
    <button className="wb-button" disabled={busy || !scriptId} onClick={compareVersions}>比较版本</button>
    {diff && <div>
      <b>{diff.identical ? "内容相同" : "新增 " + diff.addedLines + " 行 · 删除 " + diff.removedLines + " 行"}</b>
      {diff.preview.map((line, i) => <pre key={i} className="wb-diff-line">{line}</pre>)}
      {diff.previewTruncated && <small>差异预览已截断。</small>}
    </div>}

    <b>恢复历史版本（生成新版本，不改写历史）</b>
    <Dropdown className="wb-field" value={restoreVersionId} ariaLabel="选择历史版本"
      options={[{ value: "", label: "选择历史版本" }, ...versions.map(v => ({ value: v.id, label: `v${v.versionNo} · ${v.changeNote}` }))]}
      onChange={setRestoreVersionId} />
    <input className="wb-field" value={restoreNote} onChange={e => setRestoreNote(e.target.value)} placeholder="恢复原因说明" />
    <button className="wb-button" disabled={busy || !scriptId || !restoreVersionId} onClick={restoreVersion}>恢复为新版本</button>

    <b>导出脚本包</b>
    <button className="wb-button" disabled={busy || !scriptId} onClick={exportBundle}>生成导出清单</button>
    {bundle && <pre className="wb-diff-line">{bundle.length > 4000 ? bundle.slice(0, 4000) + "\n…（内容已截断，完整清单含全部版本与运行记录）" : bundle}</pre>}
  </div>;
}
