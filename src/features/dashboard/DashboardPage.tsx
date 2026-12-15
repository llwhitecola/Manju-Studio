import { Database, FolderKanban, HardDrive, Plus, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { FIDELITY_LABELS, PRIVACY_LABELS } from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

interface DashboardPageProps {
  onOpenCreate: () => void;
}

export function DashboardPage({ onOpenCreate }: DashboardPageProps) {
  const bootstrap = useAppStore((s) => s.bootstrap);
  const projects = useAppStore((s) => s.projects);
  const selectProject = useAppStore((s) => s.selectProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">工作台首页</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            本地优先的 AI 小说改编与漫剧剧本工作站 · 双 SQLite 隔离存储（WAL + 外键）
          </p>
        </div>
        <Button onClick={onOpenCreate}>
          <Plus className="h-4 w-4" />
          新建改编项目
        </Button>
      </div>

      <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center gap-1.5">
              <FolderKanban className="h-3.5 w-3.5 text-primary" />
              活跃项目
            </CardDescription>
            <CardTitle className="text-2xl">{bootstrap?.activeProjectCount ?? 0}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            已归档：{bootstrap?.archivedProjectCount ?? 0} 个
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center gap-1.5">
              <Database className="h-3.5 w-3.5 text-emerald-400" />
              FTS5 中文检索引擎
            </CardDescription>
            <CardTitle className="text-lg">
              {bootstrap?.fts5TrigramReady ? "Trigram 就绪" : "未检测到"}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            SQLite WAL + Foreign Keys 已启用
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center gap-1.5">
              <ShieldCheck className="h-3.5 w-3.5 text-amber-400" />
              当前隐私策略
            </CardDescription>
            <CardTitle className="text-sm">
              {bootstrap ? PRIVACY_LABELS[bootstrap.privacyMode] : "读取中..."}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            已配置模型：{bootstrap?.modelProfileCount ?? 0} 个
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="flex items-center gap-1.5">
              <HardDrive className="h-3.5 w-3.5 text-sky-400" />
              数据根目录
            </CardDescription>
            <CardTitle className="truncate text-xs font-mono">
              {bootstrap?.dataRoot ?? "—"}
            </CardTitle>
          </CardHeader>
          <CardContent className="truncate text-xs text-muted-foreground font-mono">
            app.db 已连接
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <div>
            <CardTitle>最近项目</CardTitle>
            <CardDescription>每个项目拥有独立的 project.db 与目录结构，互不干扰</CardDescription>
          </div>
          <Button variant="outline" size="sm" onClick={() => setActivePage("projects")}>
            查看全部项目
          </Button>
        </CardHeader>
        <CardContent>
          {projects.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-md border border-dashed border-border py-12 text-center">
              <p className="text-sm font-medium">还没有任何小说改编项目</p>
              <p className="mt-1 text-xs text-muted-foreground">
                点击右上角“新建改编项目”，系统将自动创建独立目录与 project.db
              </p>
              <Button className="mt-4" size="sm" onClick={onOpenCreate}>
                <Plus className="h-4 w-4" />
                立即创建首个项目
              </Button>
            </div>
          ) : (
            <div className="divide-y divide-border">
              {projects.slice(0, 6).map((p) => (
                <div
                  key={p.id}
                  className="flex flex-wrap items-center justify-between gap-3 py-3 first:pt-0 last:pb-0"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate font-medium">{p.name}</span>
                      <Badge variant={p.status === "active" ? "success" : "secondary"}>
                        {p.status === "active" ? "进行中" : "已归档"}
                      </Badge>
                      <Badge variant="outline">{FIDELITY_LABELS[p.fidelityLevel]}</Badge>
                    </div>
                    <p className="mt-1 truncate text-xs text-muted-foreground">
                      {p.description || "暂无项目简介"} · 单集目标 {p.targetEpisodeDuration} 秒 · 更新于{" "}
                      {formatIsoTime(p.updatedAt)}
                    </p>
                  </div>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => void selectProject(p.id, true)}
                  >
                    打开项目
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
