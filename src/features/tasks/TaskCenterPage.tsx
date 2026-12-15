import { Activity, RefreshCw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

export function TaskCenterPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const jobs = useAppStore((s) => s.jobs);
  const refreshJobs = useAppStore((s) => s.refreshJobs);

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">AI 任务中心</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            基于 SQLx 持久化的项目任务队列（支持断点续跑、暂停与取消）
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => void refreshJobs()} disabled={!activeProject}>
          <RefreshCw className="h-3.5 w-3.5" />
          刷新任务
        </Button>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Activity className="h-4 w-4 text-primary" />
            {activeProject ? `当前项目任务：${activeProject.name}` : "未选择项目"}
          </CardTitle>
          <CardDescription>
            数据直接读取自当前项目的 project.db（jobs 表）；章节分析与长任务调度将在 Stage 4 启用
          </CardDescription>
        </CardHeader>
        <CardContent>
          {!activeProject ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              请先打开一个项目以查看其持久化任务记录。
            </div>
          ) : jobs.length === 0 ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              当前项目暂无后台任务记录。
            </div>
          ) : (
            <div className="divide-y divide-border">
              {jobs.map((job) => (
                <div key={job.id} className="flex items-center justify-between py-3 text-xs">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="font-medium">{job.taskType}</span>
                      <Badge variant="outline">{job.status}</Badge>
                    </div>
                    <p className="mt-1 text-muted-foreground">
                      进度 {Math.round(job.progress * 100)}% · {job.currentStep ?? "等待中"} · 更新于{" "}
                      {formatIsoTime(job.updatedAt)}
                    </p>
                  </div>
                  <span className="font-mono text-muted-foreground">{job.id.slice(0, 8)}</span>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
