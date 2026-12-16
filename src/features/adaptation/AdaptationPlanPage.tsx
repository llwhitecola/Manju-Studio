import { useEffect, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  Clapperboard,
  Layers,
  ListVideo,
  Loader2,
  Save,
  Sparkles,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input, Textarea } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import {
  APPROVAL_LABELS,
  FIDELITY_LABELS,
  type AdaptationPlanDto,
  type EpisodeOutlineDto,
  type FidelityLevel,
  type SeasonDto,
} from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

type AdaptTab = "plan" | "seasons" | "episodes";

export function AdaptationPlanPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [tab, setTab] = useState<AdaptTab>("plan");
  const [plans, setPlans] = useState<AdaptationPlanDto[]>([]);
  const [selectedPlanId, setSelectedPlanId] = useState<string | null>(null);
  const [seasons, setSeasons] = useState<SeasonDto[]>([]);
  const [selectedSeasonId, setSelectedSeasonId] = useState<string | null>(null);
  const [episodes, setEpisodes] = useState<EpisodeOutlineDto[]>([]);

  // Generator options
  const [mode, setMode] = useState<FidelityLevel>("faithful");
  const [targetEpCount, setTargetEpCount] = useState(12);
  const [targetDuration, setTargetDuration] = useState(120);
  const [pacing, setPacing] = useState("中快节奏");
  const [instructions, setInstructions] = useState("");

  // Editable plan draft
  const [draftTitle, setDraftTitle] = useState("");
  const [draftSummary, setDraftSummary] = useState("");
  const [draftConflict, setDraftConflict] = useState("");
  const [draftStoryline, setDraftStoryline] = useState("");
  const [draftEnding, setDraftEnding] = useState("");

  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const activePlan = plans.find((p) => p.id === selectedPlanId) ?? plans[0] ?? null;

  async function loadPlans(pickId?: string) {
    if (!activeProject) return;
    try {
      const list = await ipc.adaptationPlanList(activeProject.id);
      setPlans(list);
      const chosen =
        (pickId ? list.find((p) => p.id === pickId) : undefined) ?? list[0] ?? null;
      setSelectedPlanId(chosen?.id ?? null);
      if (chosen) {
        syncDraftFromPlan(chosen);
        const sList = await ipc.seasonList(activeProject.id, chosen.id);
        setSeasons(sList);
        const firstSeason = sList[0]?.id ?? null;
        setSelectedSeasonId(firstSeason);
        if (firstSeason) {
          const eps = await ipc.episodeList(activeProject.id, firstSeason);
          setEpisodes(eps);
        } else {
          setEpisodes([]);
        }
      } else {
        setSeasons([]);
        setEpisodes([]);
      }
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  function syncDraftFromPlan(p: AdaptationPlanDto) {
    setDraftTitle(p.title);
    setDraftSummary(p.summary);
    setDraftConflict(p.mainConflict);
    setDraftStoryline(p.mainStoryline);
    setDraftEnding(p.endingPlan);
  }

  useEffect(() => {
    if (activeProject) {
      setMode(activeProject.fidelityLevel);
      setTargetDuration(activeProject.targetEpisodeDuration);
      void loadPlans();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject?.id]);

  useEffect(() => {
    if (!activeProject || !selectedSeasonId) return;
    void ipc
      .episodeList(activeProject.id, selectedSeasonId)
      .then(setEpisodes)
      .catch(() => {});
  }, [activeProject, selectedSeasonId]);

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

  async function handleGeneratePlan() {
    if (!activeProject) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const created = await ipc.adaptationPlanGenerate({
        projectId: activeProject.id,
        adaptationMode: mode,
        targetEpisodeCount: targetEpCount,
        targetEpisodeDuration: targetDuration,
        pacing,
        userInstructions: instructions.trim() || null,
      });
      setNotice(`已生成改编总纲 v${created.revision}（旧版本完整保留，可用于版本对比）`);
      await loadPlans(created.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleSavePlan(approve: boolean) {
    if (!activeProject || !activePlan) return;
    setBusy(true);
    setError(null);
    try {
      const updated = await ipc.adaptationPlanUpdate({
        projectId: activeProject.id,
        id: activePlan.id,
        title: draftTitle,
        summary: draftSummary,
        theme: activePlan.theme,
        mainConflict: draftConflict,
        protagonistGoal: activePlan.protagonistGoal,
        mainAntagonist: activePlan.mainAntagonist,
        mainStoryline: draftStoryline,
        subplotPlan: activePlan.subplotPlan,
        climaxDesign: activePlan.climaxDesign,
        endingPlan: draftEnding,
        approvalStatus: approve ? "approved" : "modified",
      });
      setNotice(approve ? `已确认改编总纲 v${updated.revision}` : "已保存总纲修改");
      await loadPlans(updated.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleGenerateEpisodes() {
    if (!activeProject || !selectedSeasonId) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const eps = await ipc.episodeOutlinesGenerate({
        projectId: activeProject.id,
        seasonId: selectedSeasonId,
        episodeCount: targetEpCount,
        targetEpisodeDuration: targetDuration,
        userInstructions: instructions.trim() || null,
      });
      setEpisodes(eps);
      setNotice(`本季分集大纲已生成，当前共 ${eps.length} 集`);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleMoveEpisode(idx: number, delta: -1 | 1) {
    if (!activeProject || !selectedSeasonId) return;
    const target = idx + delta;
    if (target < 0 || target >= episodes.length) return;
    const next = [...episodes];
    const [moved] = next.splice(idx, 1);
    next.splice(target, 0, moved);
    const updated = await ipc.episodeReorder(
      activeProject.id,
      selectedSeasonId,
      next.map((e) => e.id)
    );
    setEpisodes(updated);
  }

  async function handleApproveEpisode(ep: EpisodeOutlineDto) {
    if (!activeProject) return;
    await ipc.episodeUpsert({
      projectId: activeProject.id,
      seasonId: ep.seasonId,
      id: ep.id,
      episodeNumber: ep.episodeNumber,
      title: ep.title,
      synopsis: ep.synopsis,
      coreConflict: ep.coreConflict,
      climax: ep.climax,
      endingHook: ep.endingHook,
      nextEpisodeImpact: ep.nextEpisodeImpact,
      estimatedDuration: ep.estimatedDuration,
      status: "approved",
    });
    const refreshed = await ipc.episodeList(activeProject.id, ep.seasonId);
    setEpisodes(refreshed);
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">影视化改编规划与分集大纲</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            基于已确认小说圣经生成漫剧改编总纲、季度规划与 1～3 分钟分集大纲，所有重大删改追溯原著章节
          </p>
        </div>
      </div>

      {error && (
        <div className="rounded-md border border-destructive/40 bg-destructive/15 px-4 py-2.5 text-xs text-red-200">
          {error}
        </div>
      )}
      {notice && (
        <div className="rounded-md border border-emerald-500/40 bg-emerald-500/15 px-4 py-2.5 text-xs text-emerald-200">
          {notice}
        </div>
      )}

      {/* Sub-navigation tabs */}
      <div className="flex gap-1.5 border-b border-border pb-2">
        {(
          [
            { id: "plan", label: `改编总纲 (${plans.length} 版)`, icon: Clapperboard },
            { id: "seasons", label: `季度规划 (${seasons.length})`, icon: Layers },
            { id: "episodes", label: `分集大纲 (${episodes.length})`, icon: ListVideo },
          ] as Array<{ id: AdaptTab; label: string; icon: typeof Clapperboard }>
        ).map((t) => {
          const Icon = t.icon;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors ${
                tab === t.id
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:bg-accent hover:text-foreground"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {/* Tab 1: Adaptation Plan */}
      {tab === "plan" && (
        <div className="space-y-5">
          <Card>
            <CardHeader>
              <CardTitle className="text-sm">改编参数配置与 AI 生成</CardTitle>
              <CardDescription>
                每次重新生成将创建新修订版（v2/v3…），绝不覆盖已确认历史版本
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3 text-xs">
              <div className="grid gap-3 md:grid-cols-4">
                <div className="space-y-1">
                  <label className="font-medium">改编模式</label>
                  <select
                    value={mode}
                    onChange={(e) => setMode(e.target.value as FidelityLevel)}
                    className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                  >
                    {(Object.keys(FIDELITY_LABELS) as FidelityLevel[]).map((k) => (
                      <option key={k} value={k}>
                        {FIDELITY_LABELS[k]}
                      </option>
                    ))}
                  </select>
                </div>
                <div className="space-y-1">
                  <label className="font-medium">目标总集数</label>
                  <Input
                    type="number"
                    min={1}
                    max={500}
                    value={targetEpCount}
                    onChange={(e) => setTargetEpCount(Number(e.target.value))}
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">单集目标时长（60～180s）</label>
                  <Input
                    type="number"
                    min={60}
                    max={180}
                    value={targetDuration}
                    onChange={(e) => setTargetDuration(Number(e.target.value))}
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">叙事节奏</label>
                  <Input value={pacing} onChange={(e) => setPacing(e.target.value)} />
                </div>
              </div>
              <div className="space-y-1">
                <label className="font-medium">特别改编要求（人物保留 / 删减原则 / 风格）</label>
                <Input
                  value={instructions}
                  onChange={(e) => setInstructions(e.target.value)}
                  placeholder="例如：前 3 集必须快速展开山门异变主线，保留守山弟子反转支线..."
                />
              </div>
              <Button size="sm" disabled={busy} onClick={() => void handleGeneratePlan()}>
                {busy ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" />
                )}
                生成改编总纲与季度规划
              </Button>
            </CardContent>
          </Card>

          {activePlan && (
            <Card>
              <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
                <div>
                  <CardTitle className="flex items-center gap-2 text-sm">
                    总纲修订版 v{activePlan.revision}
                    <Badge variant={activePlan.approvalStatus === "approved" ? "success" : "secondary"}>
                      {APPROVAL_LABELS[activePlan.approvalStatus]}
                    </Badge>
                  </CardTitle>
                  <CardDescription>更新于 {formatIsoTime(activePlan.updatedAt)}</CardDescription>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  {plans.length > 1 && (
                    <select
                      value={activePlan.id}
                      onChange={(e) => {
                        const chosen = plans.find((p) => p.id === e.target.value);
                        if (chosen) {
                          setSelectedPlanId(chosen.id);
                          syncDraftFromPlan(chosen);
                        }
                      }}
                      className="h-8 rounded-md border border-input bg-background px-2 text-xs"
                    >
                      {plans.map((p) => (
                        <option key={p.id} value={p.id}>
                          版本 v{p.revision} ({APPROVAL_LABELS[p.approvalStatus]})
                        </option>
                      ))}
                    </select>
                  )}
                  <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleSavePlan(false)}>
                    <Save className="h-3.5 w-3.5" />
                    保存修改
                  </Button>
                  <Button size="sm" disabled={busy} onClick={() => void handleSavePlan(true)}>
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    审核确认
                  </Button>
                </div>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="space-y-1">
                  <label className="font-medium">总纲标题</label>
                  <Input value={draftTitle} onChange={(e) => setDraftTitle(e.target.value)} />
                </div>
                <div className="grid gap-3 md:grid-cols-2">
                  <div className="space-y-1">
                    <label className="font-medium">核心故事概要</label>
                    <Textarea value={draftSummary} rows={3} onChange={(e) => setDraftSummary(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">核心矛盾</label>
                    <Textarea value={draftConflict} rows={3} onChange={(e) => setDraftConflict(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">故事主线</label>
                    <Textarea value={draftStoryline} rows={3} onChange={(e) => setDraftStoryline(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">结局规划</label>
                    <Textarea value={draftEnding} rows={3} onChange={(e) => setDraftEnding(e.target.value)} />
                  </div>
                </div>

                {activePlan.changes.length > 0 && (
                  <div className="pt-2 space-y-2">
                    <div className="font-semibold">原著保留 / 调整 / 删并依据（{activePlan.changes.length}）</div>
                    <div className="divide-y divide-border rounded border border-border">
                      {activePlan.changes.map((c) => (
                        <div key={c.id} className="p-2.5 space-y-1">
                          <div className="flex items-center gap-2">
                            <Badge variant="outline">{c.changeType}</Badge>
                            <span className="font-medium">{c.description}</span>
                          </div>
                          <p className="text-muted-foreground">
                            理由：{c.rationale} · 关联原著章节数：{c.sourceChapterIds.length}
                          </p>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </CardContent>
            </Card>
          )}
        </div>
      )}

      {/* Tab 2: Seasons */}
      {tab === "seasons" && (
        <div className="space-y-3">
          {seasons.length === 0 ? (
            <Card>
              <CardContent className="py-12 text-center text-xs text-muted-foreground">
                暂无季度规划，请先在“改编总纲”页生成总纲与季度规划。
              </CardContent>
            </Card>
          ) : (
            seasons.map((s) => (
              <Card key={s.id}>
                <CardHeader className="flex flex-row items-center justify-between pb-2">
                  <div>
                    <CardTitle className="flex items-center gap-2 text-sm">
                      第 {s.seasonNumber} 季：{s.title}
                      <Badge variant="outline">预计 {s.episodeCount} 集</Badge>
                    </CardTitle>
                    <CardDescription>{s.coreConflict}</CardDescription>
                  </div>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => {
                      setSelectedSeasonId(s.id);
                      setTab("episodes");
                    }}
                  >
                    管理本季分集 →
                  </Button>
                </CardHeader>
                <CardContent className="space-y-1.5 text-xs text-muted-foreground">
                  <p>概要：{s.synopsis}</p>
                  <p>高潮：{s.climax} · 季终悬念：{s.endingHook}</p>
                  {s.bridgeToNext && <p>下季衔接：{s.bridgeToNext}</p>}
                </CardContent>
              </Card>
            ))
          )}
        </div>
      )}

      {/* Tab 3: Episode Outlines */}
      {tab === "episodes" && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2 text-xs">
              <span className="text-muted-foreground">当前季度：</span>
              <select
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
            </div>
            <Button
              size="sm"
              disabled={busy || !selectedSeasonId}
              onClick={() => void handleGenerateEpisodes()}
            >
              {busy ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Sparkles className="h-3.5 w-3.5" />
              )}
              AI 生成本季分集大纲
            </Button>
          </div>

          {episodes.length === 0 ? (
            <Card>
              <CardContent className="py-12 text-center text-xs text-muted-foreground">
                当前季度暂无分集大纲，点击右上角按钮由 AI 生成。
              </CardContent>
            </Card>
          ) : (
            <div className="space-y-3">
              {episodes.map((ep, idx) => (
                <Card key={ep.id}>
                  <CardContent className="p-4 space-y-2 text-xs">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2 font-semibold text-sm">
                        <span>
                          EP{String(ep.episodeNumber).padStart(3, "0")} · {ep.title}
                        </span>
                        <Badge variant="outline">{ep.estimatedDuration} 秒</Badge>
                        <Badge variant={ep.status === "approved" ? "success" : "secondary"}>
                          {ep.status}
                        </Badge>
                      </div>
                      <div className="flex items-center gap-1">
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={idx === 0}
                          onClick={() => void handleMoveEpisode(idx, -1)}
                        >
                          <ArrowUp className="h-3 w-3" />
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={idx === episodes.length - 1}
                          onClick={() => void handleMoveEpisode(idx, 1)}
                        >
                          <ArrowDown className="h-3 w-3" />
                        </Button>
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => void handleApproveEpisode(ep)}
                        >
                          <CheckCircle2 className="h-3 w-3" />
                          确认大纲
                        </Button>
                      </div>
                    </div>
                    <p className="text-muted-foreground">{ep.synopsis}</p>
                    <div className="grid gap-1 text-[11px] text-muted-foreground md:grid-cols-2">
                      <div>核心冲突：{ep.coreConflict}</div>
                      <div>结尾悬念：{ep.endingHook}</div>
                    </div>
                    {ep.beats.length > 0 && (
                      <div className="flex flex-wrap gap-1.5 pt-1">
                        {ep.beats.map((b) => (
                          <span
                            key={b.id}
                            className="rounded bg-secondary px-2 py-0.5 text-[11px]"
                          >
                            #{b.beatNumber} [{b.beatType}] {b.description}
                          </span>
                        ))}
                      </div>
                    )}
                  </CardContent>
                </Card>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
