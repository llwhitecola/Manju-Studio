import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  CheckCircle2,
  FileUp,
  Loader2,
  RefreshCw,
  XCircle,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  ImportPreviewResult,
  ImportProgressEvent,
  PreviewChapterDto,
  SourceDocumentSummary,
} from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

const ENCODING_OPTIONS = [
  { value: "auto", label: "自动识别（UTF-8 / BOM / GBK / GB18030）" },
  { value: "UTF-8", label: "强制 UTF-8" },
  { value: "GB18030", label: "强制 GB18030" },
  { value: "GBK", label: "强制 GBK" },
  { value: "UTF-16LE", label: "强制 UTF-16LE" },
  { value: "UTF-16BE", label: "强制 UTF-16BE" },
];

export function NovelImportPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const selectProject = useAppStore((s) => s.selectProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [filePath, setFilePath] = useState("");
  const [encodingOverride, setEncodingOverride] = useState("auto");
  const [customRegex, setCustomRegex] = useState("");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<ImportProgressEvent | null>(null);
  const [preview, setPreview] = useState<ImportPreviewResult | null>(null);
  const [editableChapters, setEditableChapters] = useState<PreviewChapterDto[]>([]);
  const [documents, setDocuments] = useState<SourceDocumentSummary[]>([]);
  const [localError, setLocalError] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!activeProject) {
      setDocuments([]);
      return;
    }
    void ipc
      .sourceDocumentList(activeProject.id)
      .then(setDocuments)
      .catch(() => {});
  }, [activeProject]);

  if (!activeProject) {
    return (
      <Card>
        <CardContent className="flex flex-col items-center justify-center py-16 text-center">
          <p className="text-sm font-medium">请先选择一个改编项目</p>
          <p className="mt-1 text-xs text-muted-foreground">
            小说导入后将留存原始文件并写入该项目的独立 project.db
          </p>
          <Button className="mt-4" size="sm" onClick={() => setActivePage("projects")}>
            前往项目管理
          </Button>
        </CardContent>
      </Card>
    );
  }

  async function handleChooseFile() {
    setLocalError(null);
    setSuccessMsg(null);
    try {
      const selected = await open({
        multiple: false,
        title: "选择原著小说文件（TXT / EPUB / DOCX）",
        filters: [{ name: "小说文档", extensions: ["txt", "epub", "docx"] }],
      });
      if (typeof selected === "string") {
        setFilePath(selected);
        await runPreview(selected);
      }
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    }
  }

  async function runPreview(targetPath = filePath) {
    if (!activeProject || !targetPath.trim()) {
      setLocalError("请先选择要导入的 TXT / EPUB / DOCX 文件");
      return;
    }
    setBusy(true);
    setLocalError(null);
    setSuccessMsg(null);
    setProgress({ stage: "starting", progress: 0.05, message: "启动后台解析..." });

    try {
      const res = await ipc.novelImportPreview(
        {
          projectId: activeProject.id,
          filePath: targetPath.trim(),
          encodingOverride: encodingOverride === "auto" ? null : encodingOverride,
          customChapterRegex: customRegex.trim() ? customRegex.trim() : null,
        },
        (evt) => setProgress(evt)
      );
      setPreview(res);
      setEditableChapters(res.chapters);
    } catch (err) {
      const msg = err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err);
      setLocalError(msg);
      setPreview(null);
      setEditableChapters([]);
    } finally {
      setBusy(false);
    }
  }

  async function handleCancel() {
    if (!activeProject) return;
    await ipc.novelImportCancel(activeProject.id).catch(() => {});
  }

  async function handleCommit() {
    if (!activeProject || !preview) return;
    setBusy(true);
    setLocalError(null);
    setProgress({ stage: "committing", progress: 0.05, message: "正在写入原著与全文索引..." });

    try {
      const doc = await ipc.novelImportCommit(
        {
          projectId: activeProject.id,
          previewId: preview.previewId,
          chapterOverrides: editableChapters.map((c) => ({
            chapterNumber: c.chapterNumber,
            title: c.title,
            volumeTitle: c.volumeTitle,
            isIgnored: c.isIgnored,
          })),
        },
        (evt) => setProgress(evt)
      );
      setSuccessMsg(
        `导入成功：《${doc.fileName}》（v${doc.docVersion}），共写入 ${doc.chapterCount} 章，约 ${doc.characterCount.toLocaleString()} 字。`
      );
      setPreview(null);
      setEditableChapters([]);
      const updatedDocs = await ipc.sourceDocumentList(activeProject.id);
      setDocuments(updatedDocs);
      await selectProject(activeProject.id, false);
    } catch (err) {
      const msg = err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err);
      setLocalError(msg);
    } finally {
      setBusy(false);
    }
  }

  function updatePreviewChapter(idx: number, patch: Partial<PreviewChapterDto>) {
    setEditableChapters((prev) => prev.map((c, i) => (i === idx ? { ...c, ...patch } : c)));
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">小说导入与章节解析</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            支持 TXT（自动编码检测）、EPUB、DOCX；先预览并人工确认章节目录，再写入独立 project.db
          </p>
        </div>
        <Button onClick={() => void handleChooseFile()} disabled={busy}>
          <FileUp className="h-4 w-4" />
          选择小说文件
        </Button>
      </div>

      {localError && (
        <div className="rounded-md border border-destructive/40 bg-destructive/15 px-4 py-3 text-xs text-red-200">
          {localError}
        </div>
      )}

      {successMsg && (
        <div className="flex items-center justify-between rounded-md border border-emerald-500/40 bg-emerald-500/15 px-4 py-3 text-xs text-emerald-200">
          <span className="flex items-center gap-2">
            <CheckCircle2 className="h-4 w-4" />
            {successMsg}
          </span>
          <Button size="sm" variant="secondary" onClick={() => setActivePage("reader")}>
            前往章节阅读器
          </Button>
        </div>
      )}

      <Card>
        <CardHeader>
          <CardTitle className="text-sm">解析选项（支持编码手动覆盖与自定义章节正则）</CardTitle>
          <CardDescription>
            若预览出现乱码或章节切分不准，可在此调整参数并重新解析，不会污染数据库
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="grid gap-3 md:grid-cols-3">
            <div className="space-y-1.5">
              <label className="text-xs font-medium">已选文件路径</label>
              <Input
                value={filePath}
                onChange={(e) => setFilePath(e.target.value)}
                placeholder="点击右上角“选择小说文件”..."
                className="font-mono text-xs"
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-medium">TXT 编码覆盖</label>
              <select
                value={encodingOverride}
                onChange={(e) => setEncodingOverride(e.target.value)}
                className="flex h-9 w-full rounded-md border border-input bg-background px-3 py-1 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                {ENCODING_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-medium">自定义章节正则（可选）</label>
              <Input
                value={customRegex}
                onChange={(e) => setCustomRegex(e.target.value)}
                placeholder="例如：^【第\d+节】"
                className="font-mono text-xs"
              />
            </div>
          </div>

          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant="secondary"
              disabled={busy || !filePath.trim()}
              onClick={() => void runPreview()}
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <RefreshCw className="h-3.5 w-3.5" />
              )}
              重新解析预览
            </Button>
            {busy && (
              <Button size="sm" variant="destructive" onClick={() => void handleCancel()}>
                <XCircle className="h-3.5 w-3.5" />
                取消导入
              </Button>
            )}
            {progress && (
              <span className="ml-2 text-xs text-muted-foreground">
                {progress.message}（{Math.round(progress.progress * 100)}%）
              </span>
            )}
          </div>
        </CardContent>
      </Card>

      {preview && (
        <Card className="border-primary/50">
          <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-3">
            <div>
              <CardTitle className="flex items-center gap-2">
                章节目录预览：{preview.fileName}
                <Badge variant="outline">{preview.fileType.toUpperCase()}</Badge>
                <Badge variant="secondary">{preview.detectedEncoding}</Badge>
              </CardTitle>
              <CardDescription>
                共识别 {editableChapters.length} 章，总计 {preview.totalCharacters.toLocaleString()} 字；请确认目录后再入库
              </CardDescription>
            </div>
            <Button onClick={() => void handleCommit()} disabled={busy}>
              <CheckCircle2 className="h-4 w-4" />
              确认目录并入库
            </Button>
          </CardHeader>
          <CardContent className="space-y-3">
            {preview.warnings.length > 0 && (
              <div className="rounded-md border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200 space-y-1">
                {preview.warnings.map((w, i) => (
                  <div key={i} className="flex items-center gap-1.5">
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                    <span>{w}</span>
                  </div>
                ))}
              </div>
            )}

            <div className="max-h-[420px] overflow-y-auto divide-y divide-border rounded-md border border-border">
              {editableChapters.map((ch, idx) => (
                <div key={ch.chapterNumber} className="flex flex-wrap items-center gap-3 p-3 text-xs">
                  <span className="w-12 shrink-0 font-mono text-muted-foreground">
                    #{ch.chapterNumber}
                  </span>
                  <div className="min-w-[220px] flex-1 space-y-1">
                    <Input
                      value={ch.title}
                      onChange={(e) => updatePreviewChapter(idx, { title: e.target.value })}
                      className="h-7 text-xs"
                    />
                    <p className="truncate text-[11px] text-muted-foreground">
                      {ch.volumeTitle ? `[${ch.volumeTitle}] ` : ""}
                      {ch.excerpt || "（无正文摘要）"}
                    </p>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <Badge variant="outline">{ch.wordCount} 字</Badge>
                    <Badge variant={ch.confidence >= 0.85 ? "success" : "warning"}>
                      置信度 {Math.round(ch.confidence * 100)}%
                    </Badge>
                    <label className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                      <input
                        type="checkbox"
                        checked={ch.isIgnored}
                        onChange={(e) =>
                          updatePreviewChapter(idx, { isIgnored: e.target.checked })
                        }
                        className="accent-primary"
                      />
                      忽略
                    </label>
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      )}

      <Card>
        <CardHeader>
          <CardTitle className="text-sm">已导入原著版本记录（source_documents）</CardTitle>
          <CardDescription>
            原始文件已完整留存于项目 source/ 目录，重新导入将递增版本号而不破坏历史证据
          </CardDescription>
        </CardHeader>
        <CardContent>
          {documents.length === 0 ? (
            <div className="rounded-md border border-dashed border-border py-8 text-center text-xs text-muted-foreground">
              当前项目尚未导入任何原著文档。
            </div>
          ) : (
            <div className="divide-y divide-border text-xs">
              {documents.map((d) => (
                <div key={d.id} className="flex flex-wrap items-center justify-between gap-2 py-2.5">
                  <div>
                    <div className="flex items-center gap-2 font-medium">
                      <span>{d.fileName}</span>
                      <Badge variant="secondary">v{d.docVersion}</Badge>
                      <Badge variant="outline">{d.encoding}</Badge>
                    </div>
                    <p className="mt-0.5 text-[11px] text-muted-foreground font-mono">
                      SHA-256: {d.contentHash.slice(0, 16)}… · {d.chapterCount} 章 ·{" "}
                      {d.characterCount.toLocaleString()} 字 · {formatIsoTime(d.createdAt)}
                    </p>
                  </div>
                  <Button size="sm" variant="outline" onClick={() => setActivePage("reader")}>
                    打开阅读器
                  </Button>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
