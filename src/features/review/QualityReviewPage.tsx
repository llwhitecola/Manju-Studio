import { useEffect, useState } from "react";
import { Check, CheckCheck, Loader2, ShieldAlert, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type { EpisodeOutlineDto, ReviewIssueDto, ReviewTargetDto, SeasonDto } from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

export function QualityReviewPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [seasons, setSeasons] = useState<SeasonDto[]>([]);
  const [selectedSeasonId, setSelectedSeasonId] = useState<string | null>(null);
  const [episodes, setEpisodes] = useState<EpisodeOutlineDto[]>([]);
  const [selectedEpisodeId, setSelectedEpisodeId] = useState<string | null>(null);
  const [target, setTarget] = useState<ReviewTargetDto | null>(null);
  const [issues, setIssues] = useState<ReviewIssueDto[]>([]);
  const [severityFilter, setSeverityFilter] = useState<string>("all");

  const [running, setRunning] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [partial, setPartial] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!activeProject) return;
    void ipc
      .seasonList(activeProject.id)
      .then((list) => {
        setSeasons(list);
        setSelectedSeasonId(list[0]?.id ?? null);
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
        setSelectedEpisodeId(eps[0]?.id ?? null);
      })
      .catch(() => {});
  }, [activeProject, selectedSeasonId]);

  useEffect(() => {
    setTarget(null);
    setIssues([]);
    setNotice(null);
    setError(null);
    if (!activeProject || !selectedEpisodeId) return;
    const projectId = activeProject.id;
    const episodeId = selectedEpisodeId;
    let cancelled = false;
    async function loadTarget() {
      try {
        const current = await ipc.reviewTargetGet(projectId, episodeId);
        const issues = current ? await ipc.reviewIssuesList(projectId, episodeId, current.id) : [];
        if (!cancelled) {
          setTarget(current);
          setIssues(issues);
        }
      } catch (err) {
        if (!cancelled) setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
      }
    }
    void loadTarget();
    return () => { cancelled = true; };
  }, [activeProject?.id, selectedEpisodeId]);

  if (!activeProject) {
    return (
      <Card>
        <CardContent className="flex flex-col items-center justify-center py-16 text-center">
          <p className="text-sm font-medium">请先选择一个改编项目</p>
          <Button className="mt-4" size="sm" onClick={() => setActivePage("projects")}>
            前往项目管理
          </Button>
        </CardContent>
      </Card>
    );
  }

  async function handleRunReview() {
    if (!activeProject || !selectedEpisodeId || !target) return;
    setRunning(true);
    setError(null);
    setNotice(null);
    try {
      const res = await ipc.reviewRunEpisode({
        projectId: activeProject.id,
        episodeId: selectedEpisodeId,
        scriptVersionId: target.id,
      });
      setIssues(res.issues);
      setPartial(res.skippedReason !== null);
      setNotice(res.skippedReason
        ? `v${res.versionNumber} 已检查时长。 ${res.skippedReason}。`
        : `v${res.versionNumber} 的 12 项质量审核完成，共 ${res.issues.length} 条问题记录。`);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setRunning(false);
    }
  }

  async function handleSetStatus(issueId: string, status: string) {
    if (!activeProject || !selectedEpisodeId || !target) return;
    try {
      await ipc.reviewIssueUpdateStatus(activeProject.id, issueId, status);
      setIssues(await ipc.reviewIssuesList(activeProject.id, selectedEpisodeId, target.id));
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  const filtered =
    severityFilter === "all"
      ? issues
      : issues.filter((i) => i.severity === severityFilter);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">AI 质量审核（12 维一致性检查）</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            审查人物身份/性格/关系/知情范围、世界观与时间线冲突、原著遗漏、伏笔回收、集间衔接与时长合规；绝不自动修改已确认剧本
          </p>
        </div>

        <Button
          size="sm"
          disabled={running || !target}
          onClick={() => void handleRunReview()}
        >
          {running ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <ShieldAlert className="h-3.5 w-3.5" />
          )}
          执行本集质量审核
        </Button>
      </div>

      {error && (
        <div className="rounded-md border border-destructive/40 bg-destructive/15 px-4 py-2.5 text-xs text-red-200">
          {error}
        </div>
      )}
      {notice && (
        <div role="status" className={`rounded-md border px-4 py-2.5 text-xs ${
          partial ? "border-amber-500/40 bg-amber-500/15 text-amber-200" : "border-emerald-500/40 bg-emerald-500/15 text-emerald-200"
        }`}>
          {notice}
        </div>
      )}

      <div className="flex flex-wrap items-center gap-3 text-xs">
        <select
          disabled={running}
          value={selectedSeasonId ?? ""}
          onChange={(e) => setSelectedSeasonId(e.target.value)}
          className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
        >
          {seasons.map((s) => (
            <option key={s.id} value={s.id}>
              第 {s.seasonNumber} 季：{s.title}
            </option>
          ))}
        </select>

        <select
          disabled={running}
          value={selectedEpisodeId ?? ""}
          onChange={(e) => setSelectedEpisodeId(e.target.value)}
          className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
        >
          {episodes.map((ep) => (
            <option key={ep.id} value={ep.id}>
              EP{String(ep.episodeNumber).padStart(3, "0")} {ep.title}
            </option>
          ))}
        </select>

        {target && <Badge variant="outline">
          审核与导出版本 v{target.versionNumber} · {target.isApproved ? "已定稿" : "最新草稿"}
        </Badge>}

        <div className="flex gap-1 rounded-md border border-border bg-card p-1">
          {["all", "critical", "high", "medium", "low"].map((sev) => (
            <button
              key={sev}
              type="button"
              onClick={() => setSeverityFilter(sev)}
              className={`rounded px-2.5 py-1 text-[11px] font-medium ${
                severityFilter === sev
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:text-foreground"
              }`}
            >
              {sev === "all" ? "全部" : sev.toUpperCase()}
            </button>
          ))}
        </div>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-sm">审核问题列表（{filtered.length} 条）</CardTitle>
          <CardDescription>{target ? `v${target.versionNumber} 的问题记录` : "请选择已有剧本的分集"}</CardDescription>
        </CardHeader>
        <CardContent>
          {filtered.length === 0 ? (
            <div className="py-12 text-center text-xs text-muted-foreground">
              当前筛选条件下暂无质量审核问题。
            </div>
          ) : (
            <div className="space-y-3">
              {filtered.map((iss) => (
                <div key={iss.id} className="rounded-md border border-border p-3.5 text-xs space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <Badge
                        variant={
                          iss.severity === "critical" || iss.severity === "high"
                            ? "destructive"
                            : iss.severity === "medium"
                              ? "warning"
                              : "secondary"
                        }
                      >
                        {iss.severity.toUpperCase()}
                      </Badge>
                      <Badge variant="outline">{iss.issueType}</Badge>
                      <Badge variant={iss.status === "resolved" ? "success" : "secondary"}>
                        {iss.status}
                      </Badge>
                    </div>

                    <div className="flex items-center gap-1">
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => void handleSetStatus(iss.id, "accepted")}
                        title="采纳建议"
                      >
                        <Check className="h-3 w-3 text-emerald-400" />
                        采纳
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => void handleSetStatus(iss.id, "resolved")}
                        title="标记已修改解决"
                      >
                        <CheckCheck className="h-3 w-3 text-sky-400" />
                        已解决
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => void handleSetStatus(iss.id, "ignored")}
                        title="忽略"
                      >
                        <X className="h-3 w-3 text-muted-foreground" />
                        忽略
                      </Button>
                    </div>
                  </div>

                  <p className="text-foreground">{iss.description}</p>
                  <p className="text-muted-foreground">修改建议：{iss.suggestion}</p>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
