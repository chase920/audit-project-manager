import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { ArchiveRestore, HardDriveDownload, ShieldCheck } from "lucide-react";

type BackupResult = { path: string; file_count: number; total_bytes: number };

export default function ProjectBackupWorkspace({ projectPath }: { projectPath: string }) {
  const [busy, setBusy] = useState<"backup" | "restore" | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  async function createBackup() {
    if (!projectPath || busy) return;
    setError("");
    setMessage("");
    setBusy("backup");
    try {
      const parent = await open({ directory: true, multiple: false, title: "选择项目备份存放位置" });
      if (typeof parent !== "string") return;
      const result = await invoke<BackupResult>("create_project_backup", {
        projectPath, destinationParent: parent,
      });
      setMessage(`备份完成：${result.file_count} 个文件，${(result.total_bytes / 1024 / 1024).toFixed(2)} MB。位置：${result.path}`);
    } catch (reason) {
      setError(`备份失败：${String(reason)}`);
    } finally {
      setBusy(null);
    }
  }

  async function restoreBackup() {
    if (!projectPath || busy) return;
    setError("");
    setMessage("");
    setBusy("restore");
    try {
      const backup = await open({ directory: true, multiple: false, title: "选择审计项目备份文件夹" });
      if (typeof backup !== "string") return;
      if (!window.confirm("恢复会在目标位置创建一个新的项目副本，不会覆盖当前项目。是否继续？")) return;
      const parent = await open({ directory: true, multiple: false, title: "选择恢复后的项目存放位置" });
      if (typeof parent !== "string") return;
      const result = await invoke<BackupResult>("restore_project_backup", {
        backupPath: backup, destinationParent: parent,
      });
      setMessage(`恢复完成：${result.file_count} 个文件，${(result.total_bytes / 1024 / 1024).toFixed(2)} MB。请通过“打开项目”载入：${result.path}`);
    } catch (reason) {
      setError(`恢复失败：${String(reason)}`);
    } finally {
      setBusy(null);
    }
  }

  return (
    <section className="asset-section">
      <div className="section-heading">
        <h2>项目备份与恢复</h2>
        <span>包含数据库、资料、历史版本、SQL 记录和附件</span>
      </div>
      <div data-fg="12" style={{ display: "flex", flexWrap: "wrap", gap: "var(--sp-12)", alignItems: "center" }}>
        <button className="subtle-button" disabled={busy !== null} onClick={createBackup}>
          <HardDriveDownload size={15} />{busy === "backup" ? "正在备份…" : "创建完整备份"}
        </button>
        <button className="subtle-button" disabled={busy !== null} onClick={restoreBackup}>
          <ArchiveRestore size={15} />{busy === "restore" ? "正在校验并恢复…" : "校验备份并恢复"}
        </button>
        <span data-fg="6" style={{ display: "inline-flex", alignItems: "center", gap: "var(--sp-6)", color: "var(--muted)", fontSize: "var(--fs-12)" }}>
          <ShieldCheck size={15} />SHA-256 文件校验 · 不覆盖现有项目
        </span>
      </div>
      {message && <p role="status" style={{ margin: "var(--sp-12) 0 0", fontSize: "var(--fs-12)", lineHeight: 1.6, overflowWrap: "anywhere" }}>{message}</p>}
      {error && <p role="alert" style={{ margin: "var(--sp-12) 0 0", color: "var(--danger, #b42318)", fontSize: "var(--fs-12)" }}>{error}</p>}
      <p style={{ margin: "var(--sp-10) 0 0", color: "var(--muted)", fontSize: "var(--fs-11)", lineHeight: 1.6 }}>
        备份前会请求 SQLite 完成 WAL 检查点；恢复前逐文件核对清单和 SHA-256，并检查数据库完整性。请将备份保存到项目目录之外。校验清单用于发现损坏，不是数字签名。
      </p>
    </section>
  );
}
