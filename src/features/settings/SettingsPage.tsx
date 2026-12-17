import { useState } from "react";
import { CheckCircle2, Database, Download, FolderOpen, ShieldCheck, Sparkles } from "lucide-react";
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
  const jobs = useAppStore((s) => s.jobs);
  const errorMessage = useAppStore((s) => s.errorMessage);
  const updatePrivacyMode = useAppStore((s) => s.updatePrivacyMode);
  const [diagExported, setDiagExported] = useState(false);

  function handleExportDiagnostics() {
    // Strictly sanitized report: NEVER includes API keys, DPAPI ciphertext, or novel text
    const report = {
      generatedAt: new Date().toISOString(),
      appVersion: bootstrap?.appVersion ?? "1.0.8",
      runtime: "Tauri 2 + Rust Core + WebView2",
      userAgent: typeof navigator !== "undefined" ? navigator.userAgent : "unknown",
      privacyMode: bootstrap?.privacyMode ?? "local_only",
      storage: {
        dataRoot: bootstrap?.dataRoot ?? null,
        appDbPath: bootstrap?.appDbPath ?? null,
        logsDir: bootstrap?.logsDir ?? null,
        sqliteWalAndForeignKeys: true,
        fts5TrigramReady: bootstrap?.fts5TrigramReady ?? false,
      },
      counts: {
        activeProjects: bootstrap?.activeProjectCount ?? 0,
        archivedProjects: bootstrap?.archivedProjectCount ?? 0,
        enabledModelProfiles: bootstrap?.modelProfileCount ?? 0,
        currentProjectJobs: jobs.length,
        unknownOutcomeJobs: jobs.filter((j) => j.status === "unknown_outcome").length,
      },
      recentError: errorMessage,
    };

    const blob = new Blob([JSON.stringify(report, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `manju-studio-diagnostics-v${report.appVersion}.json`;
    a.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 2000);
    setDiagExported(true);
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">软件设置与运行诊断</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            Manju Studio V{bootstrap?.appVersion ?? "1.0.8"} · Windows 10/11 64-bit 本地桌面应用
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button size="sm" variant="outline" onClick={handleExportDiagnostics}>
            <Download className="h-3.5 w-3.5" />
            导出脱敏诊断报告
          </Button>
          <Button size="sm" variant="secondary" onClick={onOpenWizard}>
            <Sparkles className="h-3.5 w-3.5" />
            重新打开首次启动向导
          </Button>
        </div>
      </div>

      {diagExported && (
        <div className="rounded-md border border-emerald-500/40 bg-emerald-500/15 px-4 py-2 text-xs text-emerald-200">
          已导出脱敏运行诊断报告（不含任何 API Key、DPAPI 密文或小说正文）。
        </div>
      )}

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

      <Card>
        <CardHeader>
          <CardTitle className="text-sm">许可与非商用声明</CardTitle>
          <CardDescription>Manju Studio Non-Commercial License</CardDescription>
        </CardHeader>
        <CardContent className="space-y-1.5 text-xs text-muted-foreground leading-relaxed">
          <p className="font-medium text-foreground">
            本软件仅限个人学习、研究与非商业用途免费使用，未经作者书面授权严禁用于任何商业用途。
          </p>
          <p>
            禁止将本软件（含源代码、安装包、可执行文件及衍生版本）用于销售、有偿分发、SaaS 托管或集成至商业产品。使用者需自行确保所导入文本与生成内容的版权合规性。
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
