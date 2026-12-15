import { useEffect } from "react";
import { Archive, ArchiveRestore, Copy, FolderOpen, Plus, Search } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { FIDELITY_LABELS, type ProjectStatus } from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

interface ProjectListPageProps {
  onOpenCreate: () => void;
}

export function ProjectListPage({ onOpenCreate }: ProjectListPageProps) {
  const projects = useAppStore((s) => s.projects);
  const activeProject = useAppStore((s) => s.activeProject);
  const searchQuery = useAppStore((s) => s.searchQuery);
  const statusFilter = useAppStore((s) => s.statusFilter);
  const setSearchQuery = useAppStore((s) => s.setSearchQuery);
  const setStatusFilter = useAppStore((s) => s.setStatusFilter);
  const refreshProjects = useAppStore((s) => s.refreshProjects);
  const selectProject = useAppStore((s) => s.selectProject);
  const toggleArchiveProject = useAppStore((s) => s.toggleArchiveProject);
  const duplicateProject = useAppStore((s) => s.duplicateProject);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void refreshProjects();
    }, 150);
    return () => window.clearTimeout(timer);
  }, [searchQuery, statusFilter, refreshProjects]);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">项目管理</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            管理全部本地小说改编项目，支持搜索、归档、复制与独立目录隔离
          </p>
        </div>
        <Button onClick={onOpenCreate}>
          <Plus className="h-4 w-4" />
          新建项目
        </Button>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <div className="relative flex-1 min-w-[240px]">
          <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-muted-foreground" />
          <Input
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="按项目名称、原著标题或简介搜索..."
            className="pl-9"
          />
        </div>

        <div className="flex items-center gap-1 rounded-md border border-border bg-card p-1">
          {(["all", "active", "archived"] as Array<"all" | ProjectStatus>).map((st) => (
            <button
              key={st}
              type="button"
              onClick={() => setStatusFilter(st)}
              className={`rounded px-3 py-1 text-xs font-medium transition-colors ${
                statusFilter === st
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:text-foreground"
              }`}
            >
              {st === "all" ? "全部" : st === "active" ? "进行中" : "已归档"}
            </button>
          ))}
        </div>
      </div>

      {projects.length === 0 ? (
        <Card>
          <CardContent className="flex flex-col items-center justify-center py-14 text-center">
            <p className="text-sm font-medium">没有匹配的项目</p>
            <p className="mt-1 text-xs text-muted-foreground">
              尝试调整搜索关键词，或创建一个新的本地项目
            </p>
          </CardContent>
        </Card>
      ) : (
        <div className="grid gap-4 md:grid-cols-2">
          {projects.map((p) => {
            const isSelected = activeProject?.id === p.id;
            return (
              <Card
                key={p.id}
                className={isSelected ? "border-primary/70 ring-1 ring-primary/40" : ""}
              >
                <CardContent className="space-y-3 p-5">
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <h3 className="truncate text-base font-semibold">{p.name}</h3>
                        <Badge variant={p.status === "active" ? "success" : "secondary"}>
                          {p.status === "active" ? "进行中" : "已归档"}
                        </Badge>
                      </div>
                      {p.sourceTitle && (
                        <p className="mt-0.5 truncate text-xs text-muted-foreground">
                          原著：《{p.sourceTitle}》
                        </p>
                      )}
                    </div>
                    <Badge variant="outline">{p.targetEpisodeDuration}s/集</Badge>
                  </div>

                  <p className="line-clamp-2 text-xs text-muted-foreground">
                    {p.description || "暂无简介"}
                  </p>

                  <div className="rounded bg-background/60 px-2.5 py-1.5 font-mono text-[11px] text-muted-foreground truncate">
                    {p.rootPath}
                  </div>

                  <div className="flex flex-wrap items-center justify-between gap-2 pt-1 text-xs text-muted-foreground">
                    <span>
                      {FIDELITY_LABELS[p.fidelityLevel]} · 更新于 {formatIsoTime(p.updatedAt)}
                    </span>
                    <div className="flex items-center gap-1.5">
                      <Button
                        size="sm"
                        variant="default"
                        onClick={() => void selectProject(p.id, true)}
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                        详情
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => void duplicateProject(p.id)}
                        title="复制为独立新项目"
                      >
                        <Copy className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => void toggleArchiveProject(p.id, p.status === "active")}
                        title={p.status === "active" ? "归档项目" : "取消归档"}
                      >
                        {p.status === "active" ? (
                          <Archive className="h-3.5 w-3.5" />
                        ) : (
                          <ArchiveRestore className="h-3.5 w-3.5" />
                        )}
                      </Button>
                    </div>
                  </div>
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
