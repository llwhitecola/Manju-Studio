import { useState } from "react";
import { History, RotateCcw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type { CharacterVisualProfileDto, CharacterVisualRevisionDto } from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";

interface Props {
  projectId: string;
  revisions: CharacterVisualRevisionDto[];
  onRestored: (profile: CharacterVisualProfileDto) => Promise<void>;
  onError: (msg: string) => void;
  onNotice: (msg: string) => void;
}

export function VisualRevisionHistory({
  projectId,
  revisions,
  onRestored,
  onError,
  onNotice,
}: Props) {
  const [selectedId, setSelectedId] = useState<string | null>(revisions[0]?.id ?? null);
  const [busy, setBusy] = useState(false);

  const selected = revisions.find((r) => r.id === selectedId) ?? revisions[0] ?? null;

  async function handleRestore(rev: CharacterVisualRevisionDto) {
    setBusy(true);
    try {
      const restored = await ipc.visualRevisionRestore(projectId, rev.id);
      onNotice(`已将基础视觉档案恢复至历史版本 v${rev.revisionNumber}（新版本号 v${restored.version}）`);
      await onRestored(restored);
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  if (revisions.length === 0) {
    return (
      <div className="rounded-md border border-dashed border-border py-12 text-center text-xs text-muted-foreground">
        暂无历史修订记录。保存或更新人物视觉档案与造型后将自动记录版本历史。
      </div>
    );
  }

  return (
    <div className="grid gap-4 lg:grid-cols-12">
      <Card className="lg:col-span-5">
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <History className="h-4 w-4 text-primary" />
            历史版本记录（{revisions.length}）
          </CardTitle>
          <CardDescription>恢复历史版本将创建新修订记录，绝不删除中间历史</CardDescription>
        </CardHeader>
        <CardContent className="max-h-[420px] overflow-y-auto space-y-2 text-xs">
          {revisions.map((r) => (
            <div
              key={r.id}
              onClick={() => setSelectedId(r.id)}
              className={`cursor-pointer rounded border p-2.5 space-y-1 ${
                selected?.id === r.id ? "border-primary bg-primary/10" : "border-border hover:bg-accent/40"
              }`}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-semibold">
                  v{r.revisionNumber} · {r.lookId ? "造型变更" : "基础视觉档案"}
                </span>
                <Badge variant="outline">{r.changeSource}</Badge>
              </div>
              <div className="text-[11px] text-muted-foreground">{r.changeReason || "—"}</div>
              <div className="text-[10px] font-mono text-muted-foreground">
                {formatIsoTime(r.createdAt)}
              </div>
            </div>
          ))}
        </CardContent>
      </Card>

      <Card className="lg:col-span-7">
        <CardHeader className="flex flex-row items-center justify-between pb-2">
          <div>
            <CardTitle className="text-sm">
              {selected ? `版本 v${selected.revisionNumber} 快照详情` : "选择版本查看快照"}
            </CardTitle>
            <CardDescription>{selected?.changeReason ?? ""}</CardDescription>
          </div>
          {selected && !selected.lookId && (
            <Button size="sm" variant="secondary" disabled={busy} onClick={() => void handleRestore(selected)}>
              <RotateCcw className="h-3.5 w-3.5" />
              恢复此版本
            </Button>
          )}
        </CardHeader>
        <CardContent>
          <pre className="max-h-[380px] overflow-auto rounded bg-background p-3 font-mono text-[11px] whitespace-pre-wrap">
            {selected ? JSON.stringify(selected.snapshot, null, 2) : "—"}
          </pre>
        </CardContent>
      </Card>
    </div>
  );
}
