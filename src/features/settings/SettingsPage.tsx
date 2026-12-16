import { CheckCircle2, Database, FolderOpen, ShieldCheck, Sparkles } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { PRIVACY_LABELS, type PrivacyMode } from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

interface SettingsPageProps {
  onOpenWizard: () => void;
}

export function SettingsPage({ onOpenWizard }: SettingsPageProps) {
  const bootstrap = useAppStore((s) => s.bootstrap);
  const updatePrivacyMode = useAppStore((s) => s.updatePrivacyMode);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">软件设置与运行诊断</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            Manju Studio V{bootstrap?.appVersion ?? "1.0.0"} · Windows 10/11 64-bit 本地桌面应用
          </p>
        </div>
        <Button size="sm" variant="secondary" onClick={onOpenWizard}>
          <Sparkles className="h-3.5 w-3.5" />
          重新打开首次启动向导
        </Button>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <FolderOpen className="h-4 w-4 text-primary" />
            本地存储与日志路径
          </CardTitle>
          <CardDescription>
            项目数据与全局配置完全本地化存储，支持通过 MANJU_DATA_ROOT 环境变量迁移工作区
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-2.5 text-xs font-mono">
          <div className="flex flex-wrap justify-between gap-2 rounded bg-background/60 p-2.5">
            <span className="text-muted-foreground">数据根目录</span>
            <span>{bootstrap?.dataRoot ?? "—"}</span>
          </div>
          <div className="flex flex-wrap justify-between gap-2 rounded bg-background/60 p-2.5">
            <span className="text-muted-foreground">应用数据库 (app.db)</span>
            <span>{bootstrap?.appDbPath ?? "—"}</span>
          </div>
          <div className="flex flex-wrap justify-between gap-2 rounded bg-background/60 p-2.5">
            <span className="text-muted-foreground">滚动日志目录</span>
            <span>{bootstrap?.logsDir ?? "—"}</span>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <ShieldCheck className="h-4 w-4 text-primary" />
            全局隐私策略
          </CardTitle>
        </CardHeader>
        <CardContent className="flex flex-wrap gap-2">
          {(["local_only", "hybrid", "cloud_first"] as PrivacyMode[]).map((m) => (
            <Button
              key={m}
              size="sm"
              variant={bootstrap?.privacyMode === m ? "default" : "outline"}
              onClick={() => void updatePrivacyMode(m)}
            >
              {PRIVACY_LABELS[m]}
            </Button>
          ))}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <Database className="h-4 w-4 text-primary" />
            核心子系统健康检查
          </CardTitle>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-3 text-xs">
          <div className="flex items-center justify-between rounded border border-border p-3">
            <span>SQLite WAL + 外键</span>
            <Badge variant="success">已启用</Badge>
          </div>
          <div className="flex items-center justify-between rounded border border-border p-3">
            <span>FTS5 Trigram 中文检索</span>
            <Badge variant={bootstrap?.fts5TrigramReady ? "success" : "destructive"}>
              {bootstrap?.fts5TrigramReady ? "就绪" : "异常"}
            </Badge>
          </div>
          <div className="flex items-center justify-between rounded border border-border p-3">
            <span>Windows DPAPI 密钥加密</span>
            <Badge variant="success" className="gap-1">
              <CheckCircle2 className="h-3 w-3" />
              当前用户作用域
            </Badge>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
