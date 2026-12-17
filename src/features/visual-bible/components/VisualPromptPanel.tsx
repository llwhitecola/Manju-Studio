import { useState } from "react";
import { Copy, Download, FileText, Sparkles } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type { CharacterVisualLookDto, CharacterVisualProfileDto } from "@/lib/ipc/types";

interface Props {
  projectId: string;
  characterId: string;
  profile: CharacterVisualProfileDto | null;
  looks: CharacterVisualLookDto[];
  onError: (msg: string) => void;
  onNotice: (msg: string) => void;
}

export function VisualPromptPanel({
  projectId,
  characterId,
  profile,
  looks,
  onError,
  onNotice,
}: Props) {
  const [selectedLookId, setSelectedLookId] = useState("");
  const [composedText, setComposedText] = useState("");
  const [busy, setBusy] = useState(false);

  async function handleCompose() {
    setBusy(true);
    try {
      const text = await ipc.visualPromptCompose(projectId, characterId, selectedLookId || null);
      setComposedText(text);
      onNotice("已根据结构化视觉属性自动整理提示词文本（未改动原始结构化设定）");
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleCopy() {
    if (!composedText) return;
    try {
      await navigator.clipboard.writeText(composedText);
      onNotice("已复制到剪贴板");
    } catch {
      onError("剪贴板复制失败，请手动全选复制");
    }
  }

  async function handleExportSingle(format: "json" | "markdown" | "txt" | "zip") {
    setBusy(true);
    try {
      const res = await ipc.visualPackExport({
        projectId,
        characterIds: [characterId],
        format,
        includeAssets: format === "zip",
      });
      onNotice(`已导出 ${format.toUpperCase()} 至：${res.outputPath}`);
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  if (!profile) {
    return (
      <div className="rounded-md border border-dashed border-border py-12 text-center text-xs text-muted-foreground">
        请先在「基础视觉」标签页创建并保存人物视觉档案后，再整理提示词文本或导出素材包。
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">人物视觉提示词文本整理（纯文字整理，不调用绘图服务）</CardTitle>
          <CardDescription>
            自动将固定视觉锚点、五官/发型/配色与选定造型的服装变化整理为可直接供外部工具使用的规范文本
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={selectedLookId}
              onChange={(e) => setSelectedLookId(e.target.value)}
              className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
            >
              <option value="">仅整理基础视觉设定</option>
              {looks.map((l) => (
                <option key={l.id} value={l.id}>
                  基础设定 + 造型：{l.lookName}
                </option>
              ))}
            </select>
            <Button size="sm" disabled={busy} onClick={() => void handleCompose()}>
              <Sparkles className="h-3.5 w-3.5" />
              自动整理描述文本
            </Button>
            <Button size="sm" variant="outline" disabled={!composedText} onClick={() => void handleCopy()}>
              <Copy className="h-3.5 w-3.5" />
              复制文本
            </Button>
          </div>
          <textarea
            rows={14}
            value={composedText}
            onChange={(e) => setComposedText(e.target.value)}
            placeholder="点击「自动整理描述文本」生成该人物的标准视觉提示词文本，生成后可自由微调或复制..."
            className="w-full rounded-md border border-input bg-background p-3 font-mono text-xs leading-relaxed"
          />
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">单人物视觉资料导出</CardTitle>
          <CardDescription>导出到项目 exports 目录，使用相对路径，不包含 API Key</CardDescription>
        </CardHeader>
        <CardContent className="flex flex-wrap gap-2">
          <Button size="sm" variant="secondary" disabled={busy} onClick={() => void handleExportSingle("zip")}>
            <Download className="h-3.5 w-3.5" />
            导出完整 ZIP 素材包（含参考图）
          </Button>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleExportSingle("json")}>
            <FileText className="h-3.5 w-3.5" />
            导出 JSON
          </Button>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleExportSingle("markdown")}>
            导出 Markdown
          </Button>
          <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleExportSingle("txt")}>
            导出 TXT
          </Button>
        </CardContent>
      </Card>
    </div>
  );
}
