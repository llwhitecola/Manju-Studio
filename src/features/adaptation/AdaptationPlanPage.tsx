import { useEffect, useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  CheckCheck,
  CheckCircle2,
  Clapperboard,
  FileText,
  Layers,
  ListVideo,
  Loader2,
  Pencil,
  Plus,
  Save,
  Search,
  Sparkles,
  X,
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

const CHANGE_TYPE_META: Record<
  string,
  { label: string; variant: "default" | "secondary" | "destructive" | "outline" | "success" | "warning" }
> = {
  keep: { label: "保留", variant: "success" },
  adjust: { label: "调整", variant: "warning" },
  merge: { label: "合并", variant: "secondary" },
  remove: { label: "删减", variant: "destructive" },
};

const EPISODE_STATUS_META: Record<
  string,
  { label: string; variant: "default" | "secondary" | "destructive" | "outline" | "success" | "warning" }
> = {
  approved: { label: "已确认", variant: "success" },
  draft: { label: "草稿", variant: "secondary" },
  scripted: { label: "已出剧本", variant: "default" },
};

const EPISODE_COUNT_PRESETS = [12, 24, 60, 120];
const PACING_PRESETS = ["快节奏强反转", "中快节奏", "稳健叙事"];

interface SeasonDraft {
  id: string | null;
  seasonNumber: number;
  title: string;
  synopsis: string;
  coreConflict: string;
  episodeCount: number;
  climax: string;
  endingHook: string;
  bridgeToNext: string;
}

interface EpisodeDraft {
  id: string | null;
  episodeNumber: number;
  title: string;
  synopsis: string;
  coreConflict: string;
  climax: string;
  endingHook: string;
  nextEpisodeImpact: string;
  estimatedDuration: number;
  status: string;
}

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
  const [targetEpCount, setTargetEpCount] = useState(24);
  const [targetDuration, setTargetDuration] = useState(120);
  const [pacing, setPacing] = useState("中快节奏");
  const [instructions, setInstructions] = useState("");
  const [epGenCount, setEpGenCount] = useState(12);
  const [epGenInstructions, setEpGenInstructions] = useState("");

  // Editable plan draft (full fields)
  const [draftTitle, setDraftTitle] = useState("");
  const [draftTheme, setDraftTheme] = useState("");
  const [draftProtagonistGoal, setDraftProtagonistGoal] = useState("");
  const [draftMainAntagonist, setDraftMainAntagonist] = useState("");
  const [draftSummary, setDraftSummary] = useState("");
  const [draftConflict, setDraftConflict] = useState("");
  const [draftStoryline, setDraftStoryline] = useState("");
  const [draftSubplotPlan, setDraftSubplotPlan] = useState("");
  const [draftClimaxDesign, setDraftClimaxDesign] = useState("");
  const [draftEnding, setDraftEnding] = useState("");
  const [changeFilter, setChangeFilter] = useState<string>("all");

  // Season editor state
  const [editingSeason, setEditingSeason] = useState<SeasonDraft | null>(null);

  // Episode editor & filter state
  const [editingEpisode, setEditingEpisode] = useState<EpisodeDraft | null>(null);
  const [epSearch, setEpSearch] = useState("");
  const [epStatusFilter, setEpStatusFilter] = useState<"all" | "approved" | "draft">("all");

  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const activePlan = plans.find((p) => p.id === selectedPlanId) ?? plans[0] ?? null;
  const activeSeason = seasons.find((s) => s.id === selectedSeasonId) ?? seasons[0] ?? null;

  const turningPointsList = useMemo(() => {
    if (!activePlan?.turningPoints) return [];
    if (Array.isArray(activePlan.turningPoints)) {
      return activePlan.turningPoints
        .map((item) => (typeof item === "string" ? item : JSON.stringify(item)))
        .filter((s) => s.trim().length > 0);
    }
    return [];
  }, [activePlan]);

  const filteredChanges = useMemo(() => {
    if (!activePlan) return [];
    if (changeFilter === "all") return activePlan.changes;
    return activePlan.changes.filter((c) => c.changeType === changeFilter);
  }, [activePlan, changeFilter]);

  const filteredEpisodes = useMemo(() => {
    const q = epSearch.trim().toLowerCase();
    return episodes.filter((ep) => {
      if (epStatusFilter === "approved" && ep.status !== "approved") return false;
      if (epStatusFilter === "draft" && ep.status === "approved") return false;
      if (!q) return true;
      return (
        ep.title.toLowerCase().includes(q) ||
        ep.synopsis.toLowerCase().includes(q) ||
        ep.coreConflict.toLowerCase().includes(q) ||
        ep.endingHook.toLowerCase().includes(q) ||
        String(ep.episodeNumber).includes(q)
      );
    });
  }, [episodes, epSearch, epStatusFilter]);

  const totalPlannedEpisodes = useMemo(
    () => seasons.reduce((acc, s) => acc + s.episodeCount, 0),
    [seasons]
  );
  const approvedEpisodeCount = useMemo(
    () => episodes.filter((e) => e.status === "approved").length,
    [episodes]
  );

  function syncDraftFromPlan(p: AdaptationPlanDto) {
    setDraftTitle(p.title);
    setDraftTheme(p.theme);
    setDraftProtagonistGoal(p.protagonistGoal);
    setDraftMainAntagonist(p.mainAntagonist);
    setDraftSummary(p.summary);
    setDraftConflict(p.mainConflict);
    setDraftStoryline(p.mainStoryline);
    setDraftSubplotPlan(p.subplotPlan);
    setDraftClimaxDesign(p.climaxDesign);
    setDraftEnding(p.endingPlan);
  }

  async function loadSeasonsForPlan(projectId: string, planId: string, preferredSeasonId?: string) {
    const sList = await ipc.seasonList(projectId, planId);
    setSeasons(sList);
    const chosenSeason =
      (preferredSeasonId ? sList.find((s) => s.id === preferredSeasonId) : undefined) ??
      sList[0] ??
      null;
    setSelectedSeasonId(chosenSeason?.id ?? null);
    if (chosenSeason) {
      const eps = await ipc.episodeList(projectId, chosenSeason.id);
      setEpisodes(eps);
      const remaining = Math.max(1, chosenSeason.episodeCount - eps.length);
      setEpGenCount(Math.min(remaining, chosenSeason.episodeCount));
    } else {
      setEpisodes([]);
    }
  }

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
        await loadSeasonsForPlan(activeProject.id, chosen.id, selectedSeasonId ?? undefined);
      } else {
        setSeasons([]);
        setSelectedSeasonId(null);
        setEpisodes([]);
      }
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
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
      .then((eps) => {
        setEpisodes(eps);
        const s = seasons.find((item) => item.id === selectedSeasonId);
        if (s) {
          const remaining = Math.max(1, s.episodeCount - eps.length);
          setEpGenCount(Math.min(remaining, s.episodeCount));
        }
      })
      .catch(() => {});
  }, [activeProject, selectedSeasonId, seasons]);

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

  async function handleSelectPlan(planId: string) {
    if (!activeProject) return;
    const chosen = plans.find((p) => p.id === planId);
    if (!chosen) return;
    setSelectedPlanId(chosen.id);
    syncDraftFromPlan(chosen);
    setEditingSeason(null);
    setEditingEpisode(null);
    try {
      await loadSeasonsForPlan(activeProject.id, chosen.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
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
      setNotice(`已生成改编总纲 v${created.revision} 及对应季度规划（旧版本已完整保留）`);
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
        theme: draftTheme,
        mainConflict: draftConflict,
        protagonistGoal: draftProtagonistGoal,
        mainAntagonist: draftMainAntagonist,
        mainStoryline: draftStoryline,
        subplotPlan: draftSubplotPlan,
        climaxDesign: draftClimaxDesign,
        endingPlan: draftEnding,
        approvalStatus: approve ? "approved" : "modified",
      });
      setNotice(approve ? `已审核确认改编总纲 v${updated.revision}` : "已保存改编总纲修改");
      await loadPlans(updated.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  function startNewSeason() {
    const nextNum = seasons.reduce((m, s) => Math.max(m, s.seasonNumber), 0) + 1;
    setEditingSeason({
      id: null,
      seasonNumber: nextNum,
      title: `第 ${nextNum} 季`,
      synopsis: "",
      coreConflict: "",
      episodeCount: 12,
      climax: "",
      endingHook: "",
      bridgeToNext: "",
    });
  }

  function startEditSeason(s: SeasonDto) {
    setEditingSeason({
      id: s.id,
      seasonNumber: s.seasonNumber,
      title: s.title,
      synopsis: s.synopsis,
      coreConflict: s.coreConflict,
      episodeCount: s.episodeCount,
      climax: s.climax,
      endingHook: s.endingHook,
      bridgeToNext: s.bridgeToNext,
    });
  }

  async function handleSaveSeason(approve: boolean) {
    if (!activeProject || !activePlan || !editingSeason) return;
    if (!editingSeason.title.trim()) {
      setError("季度标题不能为空");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const saved = await ipc.seasonUpsert({
        projectId: activeProject.id,
        adaptationPlanId: activePlan.id,
        id: editingSeason.id,
        seasonNumber: editingSeason.seasonNumber,
        title: editingSeason.title.trim(),
        synopsis: editingSeason.synopsis,
        coreConflict: editingSeason.coreConflict,
        episodeCount: Math.max(1, editingSeason.episodeCount),
        climax: editingSeason.climax,
        endingHook: editingSeason.endingHook,
        bridgeToNext: editingSeason.bridgeToNext,
        approvalStatus: approve ? "approved" : "modified",
      });
      setEditingSeason(null);
      setNotice(approve ? `已确认第 ${saved.seasonNumber} 季规划` : `已保存第 ${saved.seasonNumber} 季规划`);
      await loadSeasonsForPlan(activeProject.id, activePlan.id, saved.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleQuickApproveSeason(s: SeasonDto) {
    if (!activeProject || !activePlan) return;
    setBusy(true);
    setError(null);
    try {
      await ipc.seasonUpsert({
        projectId: activeProject.id,
        adaptationPlanId: activePlan.id,
        id: s.id,
        seasonNumber: s.seasonNumber,
        title: s.title,
        synopsis: s.synopsis,
        coreConflict: s.coreConflict,
        episodeCount: s.episodeCount,
        climax: s.climax,
        endingHook: s.endingHook,
        bridgeToNext: s.bridgeToNext,
        approvalStatus: "approved",
      });
      setNotice(`已确认第 ${s.seasonNumber} 季：${s.title}`);
      await loadSeasonsForPlan(activeProject.id, activePlan.id, s.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleGenerateEpisodes() {
    if (!activeProject || !selectedSeasonId) return;
    const count = Math.max(1, Math.min(200, Math.round(epGenCount || 1)));
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const eps = await ipc.episodeOutlinesGenerate({
        projectId: activeProject.id,
        seasonId: selectedSeasonId,
        episodeCount: count,
        targetEpisodeDuration: targetDuration,
        userInstructions: epGenInstructions.trim() || instructions.trim() || null,
      });
      setEpisodes(eps);
      setNotice(`已为本季生成 ${count} 集分集大纲，当前本季共 ${eps.length} 集`);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  function startNewEpisode() {
    const nextNum = episodes.reduce((m, e) => Math.max(m, e.episodeNumber), 0) + 1;
    setEditingEpisode({
      id: null,
      episodeNumber: nextNum,
      title: `第 ${nextNum} 集`,
      synopsis: "",
      coreConflict: "",
      climax: "",
      endingHook: "",
      nextEpisodeImpact: "",
      estimatedDuration: targetDuration,
      status: "draft",
    });
  }

  function startEditEpisode(ep: EpisodeOutlineDto) {
    setEditingEpisode({
      id: ep.id,
      episodeNumber: ep.episodeNumber,
      title: ep.title,
      synopsis: ep.synopsis,
      coreConflict: ep.coreConflict,
      climax: ep.climax,
      endingHook: ep.endingHook,
      nextEpisodeImpact: ep.nextEpisodeImpact,
      estimatedDuration: ep.estimatedDuration,
      status: ep.status,
    });
  }

  async function handleSaveEpisode(approve: boolean) {
    if (!activeProject || !selectedSeasonId || !editingEpisode) return;
    if (!editingEpisode.title.trim()) {
      setError("分集标题不能为空");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await ipc.episodeUpsert({
        projectId: activeProject.id,
        seasonId: selectedSeasonId,
        id: editingEpisode.id,
        episodeNumber: editingEpisode.episodeNumber,
        title: editingEpisode.title.trim(),
        synopsis: editingEpisode.synopsis,
        coreConflict: editingEpisode.coreConflict,
        climax: editingEpisode.climax,
        endingHook: editingEpisode.endingHook,
        nextEpisodeImpact: editingEpisode.nextEpisodeImpact,
        estimatedDuration: Math.max(60, Math.min(180, editingEpisode.estimatedDuration || 120)),
        status: approve ? "approved" : editingEpisode.status,
      });
      const refreshed = await ipc.episodeList(activeProject.id, selectedSeasonId);
      setEpisodes(refreshed);
      setEditingEpisode(null);
      setNotice(approve ? "已保存并确认分集大纲" : "已保存分集大纲");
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
    try {
      const updated = await ipc.episodeReorder(
        activeProject.id,
        selectedSeasonId,
        next.map((e) => e.id)
      );
      setEpisodes(updated);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleApproveEpisode(ep: EpisodeOutlineDto) {
    if (!activeProject) return;
    setBusy(true);
    setError(null);
    try {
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
      setNotice(`已确认 EP${String(ep.episodeNumber).padStart(3, "0")}《${ep.title}》`);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleApproveAllEpisodes() {
    if (!activeProject || !selectedSeasonId) return;
    const pending = episodes.filter((e) => e.status !== "approved");
    if (pending.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      for (const ep of pending) {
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
      }
      const refreshed = await ipc.episodeList(activeProject.id, selectedSeasonId);
      setEpisodes(refreshed);
      setNotice(`已批量确认本季 ${pending.length} 集分集大纲`);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">影视化改编规划与分集大纲</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            基于已确认小说圣经生成漫剧改编总纲、季度规划与 1～3 分钟分集大纲，所有重大删改追溯原著章节
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <div className="rounded-md border border-border bg-card px-3 py-1.5">
            <span className="text-muted-foreground">总纲版本：</span>
            <span className="font-medium">
              {activePlan ? `v${activePlan.revision} (${APPROVAL_LABELS[activePlan.approvalStatus]})` : "未生成"}
            </span>
          </div>
          <div className="rounded-md border border-border bg-card px-3 py-1.5">
            <span className="text-muted-foreground">规划体量：</span>
            <span className="font-medium">
              {seasons.length} 季 / {totalPlannedEpisodes} 集（约 {Math.round((totalPlannedEpisodes * targetDuration) / 60)} 分钟）
            </span>
          </div>
          <div className="rounded-md border border-border bg-card px-3 py-1.5">
            <span className="text-muted-foreground">当前季已确认：</span>
            <span className="font-medium">
              {approvedEpisodeCount} / {episodes.length} 集
            </span>
          </div>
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
                每次重新生成将创建新修订版（v2/v3…），绝不覆盖已确认历史版本；大集数将自动优化输出长度并支持截断扩容重试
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
                  <label className="font-medium">目标总集数（1～500）</label>
                  <Input
                    type="number"
                    min={1}
                    max={500}
                    value={targetEpCount}
                    onChange={(e) => setTargetEpCount(Number(e.target.value))}
                  />
                  <div className="flex flex-wrap gap-1 pt-0.5">
                    {EPISODE_COUNT_PRESETS.map((n) => (
                      <button
                        key={n}
                        type="button"
                        onClick={() => setTargetEpCount(n)}
                        className={`rounded border px-1.5 py-0.5 text-[10px] transition-colors ${
                          targetEpCount === n
                            ? "border-primary bg-primary/15 text-primary"
                            : "border-border text-muted-foreground hover:text-foreground"
                        }`}
                      >
                        {n} 集
                      </button>
                    ))}
                  </div>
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
                  <p className="text-[10px] text-muted-foreground">
                    预计全剧约 {Math.round((Math.max(1, targetEpCount) * Math.max(60, targetDuration)) / 60)} 分钟
                  </p>
                </div>
                <div className="space-y-1">
                  <label className="font-medium">叙事节奏</label>
                  <Input value={pacing} onChange={(e) => setPacing(e.target.value)} />
                  <div className="flex flex-wrap gap-1 pt-0.5">
                    {PACING_PRESETS.map((p) => (
                      <button
                        key={p}
                        type="button"
                        onClick={() => setPacing(p)}
                        className={`rounded border px-1.5 py-0.5 text-[10px] transition-colors ${
                          pacing === p
                            ? "border-primary bg-primary/15 text-primary"
                            : "border-border text-muted-foreground hover:text-foreground"
                        }`}
                      >
                        {p}
                      </button>
                    ))}
                  </div>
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
              <div className="flex flex-wrap items-center gap-3">
                <Button size="sm" disabled={busy} onClick={() => void handleGeneratePlan()}>
                  {busy ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Sparkles className="h-3.5 w-3.5" />
                  )}
                  生成改编总纲与季度规划
                </Button>
                {busy && (
                  <span className="text-[11px] text-muted-foreground">
                    正在调用 AI 生成总纲与季度规划，请耐心等待…
                  </span>
                )}
              </div>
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
                    <Badge variant="outline">
                      {FIDELITY_LABELS[activePlan.adaptationMode as FidelityLevel] ?? activePlan.adaptationMode}
                    </Badge>
                  </CardTitle>
                  <CardDescription>更新于 {formatIsoTime(activePlan.updatedAt)}</CardDescription>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  {plans.length > 1 && (
                    <select
                      value={activePlan.id}
                      onChange={(e) => void handleSelectPlan(e.target.value)}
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
              <CardContent className="space-y-4 text-xs">
                <div className="grid gap-3 md:grid-cols-2">
                  <div className="space-y-1">
                    <label className="font-medium">总纲标题</label>
                    <Input value={draftTitle} onChange={(e) => setDraftTitle(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">核心主题</label>
                    <Input
                      value={draftTheme}
                      onChange={(e) => setDraftTheme(e.target.value)}
                      placeholder="例如：凡人逆天改命与道心坚守"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">主角核心目标</label>
                    <Input
                      value={draftProtagonistGoal}
                      onChange={(e) => setDraftProtagonistGoal(e.target.value)}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">主要反派 / 核心阻力</label>
                    <Input
                      value={draftMainAntagonist}
                      onChange={(e) => setDraftMainAntagonist(e.target.value)}
                    />
                  </div>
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
                    <label className="font-medium">主线推进脉络</label>
                    <Textarea value={draftStoryline} rows={3} onChange={(e) => setDraftStoryline(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">支线取舍规划</label>
                    <Textarea value={draftSubplotPlan} rows={3} onChange={(e) => setDraftSubplotPlan(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">终极高潮设计</label>
                    <Textarea value={draftClimaxDesign} rows={3} onChange={(e) => setDraftClimaxDesign(e.target.value)} />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">结局落点规划</label>
                    <Textarea value={draftEnding} rows={3} onChange={(e) => setDraftEnding(e.target.value)} />
                  </div>
                </div>

                {turningPointsList.length > 0 && (
                  <div className="space-y-2 pt-1">
                    <div className="font-semibold">关键剧情转折点（{turningPointsList.length}）</div>
                    <div className="grid gap-2 md:grid-cols-2">
                      {turningPointsList.map((tp, i) => (
                        <div
                          key={`${i}-${tp.slice(0, 12)}`}
                          className="flex items-start gap-2 rounded-md border border-border bg-secondary/30 p-2.5"
                        >
                          <Badge variant="outline" className="shrink-0">
                            #{i + 1}
                          </Badge>
                          <span className="leading-relaxed text-foreground/90">{tp}</span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {activePlan.changes.length > 0 && (
                  <div className="space-y-2 pt-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="font-semibold">
                        原著保留 / 调整 / 删并依据（{filteredChanges.length}/{activePlan.changes.length}）
                      </div>
                      <div className="flex flex-wrap gap-1">
                        {[
                          { id: "all", label: "全部" },
                          { id: "keep", label: "保留" },
                          { id: "adjust", label: "调整" },
                          { id: "merge", label: "合并" },
                          { id: "remove", label: "删减" },
                        ].map((f) => (
                          <button
                            key={f.id}
                            type="button"
                            onClick={() => setChangeFilter(f.id)}
                            className={`rounded border px-2 py-0.5 text-[11px] transition-colors ${
                              changeFilter === f.id
                                ? "border-primary bg-primary/15 text-primary"
                                : "border-border text-muted-foreground hover:text-foreground"
                            }`}
                          >
                            {f.label}
                          </button>
                        ))}
                      </div>
                    </div>
                    <div className="divide-y divide-border rounded border border-border">
                      {filteredChanges.map((c) => {
                        const meta = CHANGE_TYPE_META[c.changeType] ?? {
                          label: c.changeType,
                          variant: "outline" as const,
                        };
                        return (
                          <div key={c.id} className="space-y-1 p-2.5">
                            <div className="flex flex-wrap items-center gap-2">
                              <Badge variant={meta.variant}>{meta.label}</Badge>
                              <span className="font-medium">{c.description}</span>
                            </div>
                            <p className="text-muted-foreground">
                              理由：{c.rationale || "未填写"} · 关联原著章节数：{c.sourceChapterIds.length}
                            </p>
                          </div>
                        );
                      })}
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
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="text-xs text-muted-foreground">
              {activePlan
                ? `当前总纲 v${activePlan.revision} 共规划 ${seasons.length} 季，合计预计 ${totalPlannedEpisodes} 集`
                : "请先在「改编总纲」中生成总纲后再规划季度"}
            </div>
            <Button size="sm" variant="outline" disabled={busy || !activePlan} onClick={startNewSeason}>
              <Plus className="h-3.5 w-3.5" />
              手动新增季度
            </Button>
          </div>

          {editingSeason && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {editingSeason.id ? `编辑第 ${editingSeason.seasonNumber} 季` : "新增季度规划"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setEditingSeason(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1">
                    <label className="font-medium">季号</label>
                    <Input
                      type="number"
                      min={1}
                      value={editingSeason.seasonNumber}
                      onChange={(e) =>
                        setEditingSeason({ ...editingSeason, seasonNumber: Number(e.target.value) || 1 })
                      }
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">季度标题</label>
                    <Input
                      value={editingSeason.title}
                      onChange={(e) => setEditingSeason({ ...editingSeason, title: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">预计集数</label>
                    <Input
                      type="number"
                      min={1}
                      max={200}
                      value={editingSeason.episodeCount}
                      onChange={(e) =>
                        setEditingSeason({ ...editingSeason, episodeCount: Number(e.target.value) || 1 })
                      }
                    />
                  </div>
                </div>
                <div className="grid gap-3 md:grid-cols-2">
                  <div className="space-y-1">
                    <label className="font-medium">本季概要</label>
                    <Textarea
                      rows={2}
                      value={editingSeason.synopsis}
                      onChange={(e) => setEditingSeason({ ...editingSeason, synopsis: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">核心冲突</label>
                    <Textarea
                      rows={2}
                      value={editingSeason.coreConflict}
                      onChange={(e) => setEditingSeason({ ...editingSeason, coreConflict: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">季末高潮</label>
                    <Input
                      value={editingSeason.climax}
                      onChange={(e) => setEditingSeason({ ...editingSeason, climax: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">季终悬念</label>
                    <Input
                      value={editingSeason.endingHook}
                      onChange={(e) => setEditingSeason({ ...editingSeason, endingHook: e.target.value })}
                    />
                  </div>
                </div>
                <div className="space-y-1">
                  <label className="font-medium">下季衔接</label>
                  <Input
                    value={editingSeason.bridgeToNext}
                    onChange={(e) => setEditingSeason({ ...editingSeason, bridgeToNext: e.target.value })}
                  />
                </div>
                <div className="flex justify-end gap-2">
                  <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleSaveSeason(false)}>
                    <Save className="h-3.5 w-3.5" />
                    保存季度
                  </Button>
                  <Button size="sm" disabled={busy} onClick={() => void handleSaveSeason(true)}>
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    保存并确认
                  </Button>
                </div>
              </CardContent>
            </Card>
          )}

          {seasons.length === 0 ? (
            <Card>
              <CardContent className="py-12 text-center text-xs text-muted-foreground">
                暂无季度规划，请先在“改编总纲”页生成总纲与季度规划，或点击右上角“手动新增季度”。
              </CardContent>
            </Card>
          ) : (
            seasons.map((s) => (
              <Card key={s.id}>
                <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-2">
                  <div>
                    <CardTitle className="flex flex-wrap items-center gap-2 text-sm">
                      第 {s.seasonNumber} 季：{s.title}
                      <Badge variant="outline">预计 {s.episodeCount} 集</Badge>
                      <Badge variant={s.approvalStatus === "approved" ? "success" : "secondary"}>
                        {APPROVAL_LABELS[s.approvalStatus]}
                      </Badge>
                    </CardTitle>
                    {s.coreConflict && <CardDescription>{s.coreConflict}</CardDescription>}
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Button size="sm" variant="outline" disabled={busy} onClick={() => startEditSeason(s)}>
                      <Pencil className="h-3 w-3" />
                      编辑
                    </Button>
                    {s.approvalStatus !== "approved" && (
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={busy}
                        onClick={() => void handleQuickApproveSeason(s)}
                      >
                        <CheckCircle2 className="h-3 w-3" />
                        确认
                      </Button>
                    )}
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
                  </div>
                </CardHeader>
                <CardContent className="space-y-1.5 text-xs text-muted-foreground">
                  <p>概要：{s.synopsis || "暂无"}</p>
                  <p>
                    高潮：{s.climax || "暂无"} · 季终悬念：{s.endingHook || "暂无"}
                  </p>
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
          <Card>
            <CardContent className="space-y-3 p-4 text-xs">
              <div className="flex flex-wrap items-end justify-between gap-3">
                <div className="flex flex-wrap items-end gap-3">
                  <div className="space-y-1">
                    <label className="font-medium text-muted-foreground">当前季度</label>
                    <select
                      value={selectedSeasonId ?? ""}
                      onChange={(e) => setSelectedSeasonId(e.target.value)}
                      className="flex h-8 min-w-[200px] rounded-md border border-input bg-background px-2.5 text-xs"
                    >
                      {seasons.map((s) => (
                        <option key={s.id} value={s.id}>
                          第 {s.seasonNumber} 季：{s.title}（预计 {s.episodeCount} 集）
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="w-32 space-y-1">
                    <label className="font-medium text-muted-foreground">本次生成集数</label>
                    <Input
                      type="number"
                      min={1}
                      max={200}
                      className="h-8"
                      value={epGenCount}
                      onChange={(e) => setEpGenCount(Number(e.target.value))}
                    />
                  </div>
                  <div className="min-w-[220px] flex-1 space-y-1">
                    <label className="font-medium text-muted-foreground">本批分集特别要求（可选）</label>
                    <Input
                      className="h-8"
                      value={epGenInstructions}
                      onChange={(e) => setEpGenInstructions(e.target.value)}
                      placeholder="例如：前 4 集聚焦山门试炼，第 8 集收束第一阶段反转"
                    />
                  </div>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy || !selectedSeasonId}
                    onClick={startNewEpisode}
                  >
                    <Plus className="h-3.5 w-3.5" />
                    手动新增分集
                  </Button>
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
                    AI 生成分集大纲（{epGenCount} 集）
                  </Button>
                </div>
              </div>
              <p className="text-[11px] text-muted-foreground">
                提示：单次生成超过 8 集时，系统会自动按「每批 8 集」连续分批生成并逐批保存，自动衔接前序悬念，避免长输出截断；
                {activeSeason ? ` 当前季已生成 ${episodes.length} / ${activeSeason.episodeCount} 集。` : ""}
              </p>
            </CardContent>
          </Card>

          {editingEpisode && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {editingEpisode.id
                    ? `编辑 EP${String(editingEpisode.episodeNumber).padStart(3, "0")}`
                    : "手动新增分集大纲"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setEditingEpisode(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1">
                    <label className="font-medium">集号</label>
                    <Input
                      type="number"
                      min={1}
                      value={editingEpisode.episodeNumber}
                      onChange={(e) =>
                        setEditingEpisode({ ...editingEpisode, episodeNumber: Number(e.target.value) || 1 })
                      }
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">分集标题</label>
                    <Input
                      value={editingEpisode.title}
                      onChange={(e) => setEditingEpisode({ ...editingEpisode, title: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">预计时长（60～180 秒）</label>
                    <Input
                      type="number"
                      min={60}
                      max={180}
                      value={editingEpisode.estimatedDuration}
                      onChange={(e) =>
                        setEditingEpisode({
                          ...editingEpisode,
                          estimatedDuration: Number(e.target.value) || 120,
                        })
                      }
                    />
                  </div>
                </div>
                <div className="space-y-1">
                  <label className="font-medium">本集概要</label>
                  <Textarea
                    rows={2}
                    value={editingEpisode.synopsis}
                    onChange={(e) => setEditingEpisode({ ...editingEpisode, synopsis: e.target.value })}
                  />
                </div>
                <div className="grid gap-3 md:grid-cols-2">
                  <div className="space-y-1">
                    <label className="font-medium">核心冲突</label>
                    <Input
                      value={editingEpisode.coreConflict}
                      onChange={(e) => setEditingEpisode({ ...editingEpisode, coreConflict: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">本集高潮</label>
                    <Input
                      value={editingEpisode.climax}
                      onChange={(e) => setEditingEpisode({ ...editingEpisode, climax: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">结尾悬念（ending_hook）</label>
                    <Input
                      value={editingEpisode.endingHook}
                      onChange={(e) => setEditingEpisode({ ...editingEpisode, endingHook: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">对下集影响</label>
                    <Input
                      value={editingEpisode.nextEpisodeImpact}
                      onChange={(e) =>
                        setEditingEpisode({ ...editingEpisode, nextEpisodeImpact: e.target.value })
                      }
                    />
                  </div>
                </div>
                <div className="flex justify-end gap-2">
                  <Button size="sm" variant="outline" disabled={busy} onClick={() => void handleSaveEpisode(false)}>
                    <Save className="h-3.5 w-3.5" />
                    保存草稿
                  </Button>
                  <Button size="sm" disabled={busy} onClick={() => void handleSaveEpisode(true)}>
                    <CheckCircle2 className="h-3.5 w-3.5" />
                    保存并确认
                  </Button>
                </div>
              </CardContent>
            </Card>
          )}

          {episodes.length > 0 && (
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-muted-foreground" />
                  <Input
                    className="h-8 w-56 pl-8 text-xs"
                    placeholder="搜索集号、标题、冲突或悬念..."
                    value={epSearch}
                    onChange={(e) => setEpSearch(e.target.value)}
                  />
                </div>
                <div className="flex gap-1">
                  {(
                    [
                      { id: "all", label: `全部 (${episodes.length})` },
                      { id: "approved", label: `已确认 (${approvedEpisodeCount})` },
                      { id: "draft", label: `待确认 (${episodes.length - approvedEpisodeCount})` },
                    ] as const
                  ).map((f) => (
                    <button
                      key={f.id}
                      type="button"
                      onClick={() => setEpStatusFilter(f.id)}
                      className={`rounded border px-2 py-1 text-[11px] transition-colors ${
                        epStatusFilter === f.id
                          ? "border-primary bg-primary/15 text-primary"
                          : "border-border text-muted-foreground hover:text-foreground"
                      }`}
                    >
                      {f.label}
                    </button>
                  ))}
                </div>
              </div>
              {approvedEpisodeCount < episodes.length && (
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={busy}
                  onClick={() => void handleApproveAllEpisodes()}
                >
                  <CheckCheck className="h-3.5 w-3.5" />
                  全部确认本季大纲（{episodes.length - approvedEpisodeCount}）
                </Button>
              )}
            </div>
          )}

          {episodes.length === 0 ? (
            <Card>
              <CardContent className="py-12 text-center text-xs text-muted-foreground">
                当前季度暂无分集大纲，点击上方按钮由 AI 生成或手动新增分集。
              </CardContent>
            </Card>
          ) : filteredEpisodes.length === 0 ? (
            <Card>
              <CardContent className="py-10 text-center text-xs text-muted-foreground">
                未找到匹配当前筛选条件的分集大纲。
              </CardContent>
            </Card>
          ) : (
            <div className="space-y-3">
              {filteredEpisodes.map((ep) => {
                const realIdx = episodes.findIndex((item) => item.id === ep.id);
                const statusMeta = EPISODE_STATUS_META[ep.status] ?? {
                  label: ep.status,
                  variant: "secondary" as const,
                };
                return (
                  <Card key={ep.id}>
                    <CardContent className="space-y-2 p-4 text-xs">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-2 text-sm font-semibold">
                          <span>
                            EP{String(ep.episodeNumber).padStart(3, "0")} · {ep.title}
                          </span>
                          <Badge variant="outline">{ep.estimatedDuration} 秒</Badge>
                          <Badge variant={statusMeta.variant}>{statusMeta.label}</Badge>
                          {ep.needsRevalidation && <Badge variant="warning">待重新校验</Badge>}
                        </div>
                        <div className="flex flex-wrap items-center gap-1">
                          <Button
                            size="sm"
                            variant="outline"
                            disabled={busy || realIdx <= 0}
                            title="上移"
                            onClick={() => void handleMoveEpisode(realIdx, -1)}
                          >
                            <ArrowUp className="h-3 w-3" />
                          </Button>
                          <Button
                            size="sm"
                            variant="outline"
                            disabled={busy || realIdx < 0 || realIdx >= episodes.length - 1}
                            title="下移"
                            onClick={() => void handleMoveEpisode(realIdx, 1)}
                          >
                            <ArrowDown className="h-3 w-3" />
                          </Button>
                          <Button
                            size="sm"
                            variant="outline"
                            disabled={busy}
                            onClick={() => startEditEpisode(ep)}
                          >
                            <Pencil className="h-3 w-3" />
                            编辑
                          </Button>
                          {ep.status !== "approved" && (
                            <Button
                              size="sm"
                              variant="secondary"
                              disabled={busy}
                              onClick={() => void handleApproveEpisode(ep)}
                            >
                              <CheckCircle2 className="h-3 w-3" />
                              确认大纲
                            </Button>
                          )}
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={() => setActivePage("script-editor")}
                          >
                            <FileText className="h-3 w-3" />
                            写剧本 →
                          </Button>
                        </div>
                      </div>
                      <p className="text-muted-foreground">{ep.synopsis}</p>
                      <div className="grid gap-1 text-[11px] text-muted-foreground md:grid-cols-2">
                        <div>核心冲突：{ep.coreConflict || "暂无"}</div>
                        <div>本集高潮：{ep.climax || "暂无"}</div>
                        <div>结尾悬念：{ep.endingHook || "暂无"}</div>
                        {ep.nextEpisodeImpact && <div>对下集影响：{ep.nextEpisodeImpact}</div>}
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
                );
              })}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
