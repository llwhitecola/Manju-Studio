import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { ArchiveRestore, CheckCircle2, Download, HardDriveDownload, Loader2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  BackupResultDto,
  EpisodeOutlineDto,
  ExportFormat,
  ExportResultDto,
  ExportScope,
  SeasonDto,
} from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

export function ExportCenterPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const refreshProjects = useAppStore((s) => s.refreshProjects);
  const selectProject = useAppStore((s) => s.selectProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [seasons, setSeasons] = useState<SeasonDto[]>([]);
  const [selectedSeasonId, setSelectedSeasonId] = useState<string>("");
  const [episodes, setEpisodes] = useState<EpisodeOutlineDto[]>([]);
  const [selectedEpisodeId, setSelectedEpisodeId] = useState<string>("");

  const [scope, setScope] = useState<ExportScope>("full_season");
  const [format, setFormat] = useState<ExportFormat>("docx");
  const [busy, setBusy] = useState(false);
  const [exportResult, setExportResult] = useState<ExportResultDto | null>(null);
  const [backupResult, setBackupResult] = useState<BackupResultDto | null>(null);
  const [restoreMsg, setRestoreMsg] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!activeProject) return;
    void ipc
      .seasonList(activeProject.id)
      .then((list) => {
        setSeasons(list);
        setSelectedSeasonId(list[0]?.id ?? "");
      })
      .catch(() => {});
  }, [activeProject]);

  useEffect(() => {
    if (!activeProject || !selectedSeasonId) {
      setEpisodes([]);
      return;
    }
    void ipc
      .episodeList(activeProject.id, selectedSeasonId)
      .then((eps) => {
        setEpisodes(eps);
        setSelectedEpisodeId(eps[0]?.id ?? "");
      })
      .catch(() => {});
  }, [activeProject, selectedSeasonId]);

  async function handleExport() {
    if (!activeProject) return;
    setBusy(true);
    setError(null);
    setExportResult(null);
    try {
      const res = await ipc.exportGenerate({
        projectId: activeProject.id,
        scope,
        format,
        seasonId: scope === "full_season" ? selectedSeasonId || null : null,
        episodeIds:
          scope === "single_episode" && selectedEpisodeId ? [selectedEpisodeId] : null,
      });
      setExportResult(res);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleBackup() {
    if (!activeProject) return;
    setBusy(true);
    setError(null);
    setBackupResult(null);
    try {
      const res = await ipc.projectBackup(activeProject.id);
      setBackupResult(res);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleRestore() {
    setError(null);
    setRestoreMsg(null);
    try {
      const picked = await open({
        multiple: false,
        title: "选择 Manju Studio 项目备份包 (.zip)",
        filters: [{ name: "备份包", extensions: ["zip"] }],
      });
      if (typeof picked !== "string") return;
      setBusy(true);
      const restored = await ipc.projectRestore(picked);
      await refreshProjects();
      await selectProject(restored.id, false);
      setRestoreMsg(`已成功恢复项目「${restored.name}」（含原著与独立 project.db）`);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-xl font-semibold tracking-tight">导出中心与一致性备份恢复</h1>
        <p className="mt-1 text-xs text-muted-foreground">
          支持 TXT、Markdown、专业中文排版 DOCX、JSON 导出，以及基于 SQLite VACUUM INTO 的无密钥一致性备份包
        </p>
      </div>

      {error && (
        <div className="rounded-md border border-destructive/40 bg-destructive/15 px-4 py-2.5 text-xs text-red-200">
          {error}
        </div>
      )}

      {/* Script & Bible Export */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <Download className="h-4 w-4 text-primary" />
            剧本与小说圣经导出
          </CardTitle>
          <CardDescription>
            {activeProject
              ? `导出文件默认保存至 ${activeProject.rootPath}\\exports\\`
              : "请先选择一个项目"}
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4 text-xs">
          {!activeProject ? (
            <Button size="sm" onClick={() => setActivePage("projects")}>
              前往选择项目
            </Button>
          ) : (
            <>
              <div className="grid gap-3 md:grid-cols-4">
                <div className="space-y-1">
                  <label className="font-medium">导出范围</label>
                  <select
                    value={scope}
                    onChange={(e) => setScope(e.target.value as ExportScope)}
                    className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                  >
                    <option value="full_season">全季分集剧本</option>
                    <option value="single_episode">单集剧本</option>
                    <option value="story_bible">小说圣经与审核报告</option>
                  </select>
                </div>

                <div className="space-y-1">
                  <label className="font-medium">导出格式</label>
                  <select
                    value={format}
                    onChange={(e) => setFormat(e.target.value as ExportFormat)}
                    className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                  >
                    <option value="docx">DOCX（专业中文剧本排版）</option>
                    <option value="markdown">Markdown (.md)</option>
                    <option value="txt">纯文本 (.txt)</option>
                    <option value="json">结构化 JSON (.json)</option>
                  </select>
                </div>

                {scope === "full_season" && (
                  <div className="space-y-1 md:col-span-2">
                    <label className="font-medium">选择季度</label>
                    <select
                      value={selectedSeasonId}
                      onChange={(e) => setSelectedSeasonId(e.target.value)}
                      className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                    >
                      {seasons.map((s) => (
                        <option key={s.id} value={s.id}>
                          第 {s.seasonNumber} 季：{s.title}
                        </option>
                      ))}
                    </select>
                  </div>
                )}

                {scope === "single_episode" && (
                  <div className="space-y-1 md:col-span-2">
                    <label className="font-medium">选择分集</label>
                    <select
                      value={selectedEpisodeId}
                      onChange={(e) => setSelectedEpisodeId(e.target.value)}
                      className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                    >
                      {episodes.map((ep) => (
                        <option key={ep.id} value={ep.id}>
                          EP{String(ep.episodeNumber).padStart(3, "0")} {ep.title}
                        </option>
                      ))}
                    </select>
                  </div>
                )}
              </div>

              <Button size="sm" disabled={busy} onClick={() => void handleExport()}>
                {busy ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Download className="h-3.5 w-3.5" />
                )}
                立即导出
              </Button>

              {exportResult && (
                <div className="flex items-center gap-2 rounded border border-emerald-500/40 bg-emerald-500/10 p-3 text-emerald-200">
                  <CheckCircle2 className="h-4 w-4 shrink-0" />
                  <span className="font-mono break-all">
                    已导出至 {exportResult.outputPath}（{exportResult.bytesWritten.toLocaleString()}{" "}
                    字节，共 {exportResult.itemCount} 项）
                  </span>
                </div>
              )}
            </>
          )}
        </CardContent>
      </Card>

      {/* Consistent Project Backup & Restore */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <HardDriveDownload className="h-4 w-4 text-primary" />
            项目完整性备份与迁机恢复
          </CardTitle>
          <CardDescription>
            备份包采用 SQLite VACUUM INTO 一致性快照 + SHA-256 校验清单，严禁包含任何 API Key 或 DPAPI 密文
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          <div className="flex flex-wrap gap-2">
            <Button
              size="sm"
              variant="secondary"
              disabled={busy || !activeProject}
              onClick={() => void handleBackup()}
            >
              <HardDriveDownload className="h-3.5 w-3.5" />
              立即备份当前项目 (.zip)
            </Button>
            <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleRestore()}>
              <ArchiveRestore className="h-3.5 w-3.5" />
              从备份包恢复项目
            </Button>
          </div>

          {backupResult && (
            <div className="rounded border border-emerald-500/40 bg-emerald-500/10 p-3 text-emerald-200 font-mono break-all">
              ✅ 备份成功：{backupResult.backupPath}（{backupResult.bytesWritten.toLocaleString()} 字节，含{" "}
              {backupResult.fileCount} 个文件）
            </div>
          )}

          {restoreMsg && (
            <div className="flex items-center gap-2 rounded border border-emerald-500/40 bg-emerald-500/10 p-3 text-emerald-200">
              <Badge variant="success">已恢复</Badge>
              <span>{restoreMsg}</span>
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
