import { useEffect, useRef, useState } from "react";
import {
  AlertTriangle,
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  Clock,
  FileDiff,
  Loader2,
  Plus,
  Redo2,
  RefreshCw,
  Save,
  Sparkles,
  Trash2,
  Undo2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input, Textarea } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  CharacterVisualLookDto,
  CharacterVisualOverviewItem,
  DurationReport,
  EpisodeOutlineDto,
  SceneCharacterRef,
  SceneItem,
  ScriptContentPayload,
  ScriptDiffDto,
  ScriptVersionDto,
  SeasonDto,
} from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

function emptyScene(sceneNumber: number): SceneItem {
  return {
    sceneNumber,
    location: "未指定地点",
    timeDescription: "日",
    characters: [],
    characterRefs: [],
    sceneDescription: "",
    actions: [{ text: "", durationSecs: 2.5 }],
    expressions: [],
    dialogues: [{ character: "", line: "", emotion: "" }],
    narration: [],
    innerMonologue: [],
    emotionCues: [],
    soundEffects: [],
    transition: "切至",
    transitionSecs: 1.0,
    pauseSecs: 1.5,
    estimatedDurationSecs: 5,
  };
}

export function ScriptEditorPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [seasons, setSeasons] = useState<SeasonDto[]>([]);
  const [selectedSeasonId, setSelectedSeasonId] = useState<string | null>(null);
  const [episodes, setEpisodes] = useState<EpisodeOutlineDto[]>([]);
  const [selectedEpisodeId, setSelectedEpisodeId] = useState<string | null>(null);

  const [versions, setVersions] = useState<ScriptVersionDto[]>([]);
  const [activeVersionId, setActiveVersionId] = useState<string | null>(null);
  const [draft, setDraft] = useState<ScriptContentPayload | null>(null);
  const [durationReport, setDurationReport] = useState<DurationReport | null>(null);
  const [diffResult, setDiffResult] = useState<ScriptDiffDto | null>(null);

  // Undo / Redo stacks
  const [undoStack, setUndoStack] = useState<ScriptContentPayload[]>([]);
  const [redoStack, setRedoStack] = useState<ScriptContentPayload[]>([]);

  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [visualChars, setVisualChars] = useState<CharacterVisualOverviewItem[]>([]);
  const [looksByChar, setLooksByChar] = useState<Record<string, CharacterVisualLookDto[]>>({});
  const durationTimerRef = useRef<number | null>(null);
  const durationSeqRef = useRef(0);

  useEffect(() => {
    if (!activeProject) return;
    void ipc
      .visualProfileList(activeProject.id)
      .then((list) => setVisualChars(list))
      .catch(() => {});
  }, [activeProject]);

  async function ensureLooksLoaded(characterId: string) {
    if (!activeProject || looksByChar[characterId]) return;
    try {
      const list = await ipc.visualLookList(activeProject.id, characterId);
      setLooksByChar((prev) => ({ ...prev, [characterId]: list }));
    } catch {
      // Ignore if character has no looks yet
    }
  }

  const activeVersion = versions.find((v) => v.id === activeVersionId) ?? null;

  useEffect(() => {
    return () => {
      if (durationTimerRef.current !== null) {
        window.clearTimeout(durationTimerRef.current);
      }
    };
  }, []);

  function scheduleDurationEstimate(scenes: SceneItem[]) {
    if (durationTimerRef.current !== null) {
      window.clearTimeout(durationTimerRef.current);
    }
    const seq = ++durationSeqRef.current;
    durationTimerRef.current = window.setTimeout(() => {
      void ipc
        .scriptEstimateDuration(scenes)
        .then((rep) => {
          if (seq === durationSeqRef.current) {
            setDurationReport(rep);
          }
        })
        .catch(() => {});
    }, 250);
  }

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
        if (!selectedEpisodeId || !eps.some((e) => e.id === selectedEpisodeId)) {
          setSelectedEpisodeId(eps[0]?.id ?? null);
        }
      })
      .catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject, selectedSeasonId]);

  async function loadVersions(epId: string, pickVerId?: string) {
    if (!activeProject) return;
    try {
      const list = await ipc.scriptVersionsList(activeProject.id, epId);
      setVersions(list);
      const chosen =
        (pickVerId ? list.find((v) => v.id === pickVerId) : undefined) ?? list[0] ?? null;
      setActiveVersionId(chosen?.id ?? null);
      setDraft(chosen ? chosen.content : null);
      setDurationReport(chosen ? chosen.durationReport : null);
      setUndoStack([]);
      setRedoStack([]);
      setDiffResult(null);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  useEffect(() => {
    if (selectedEpisodeId) {
      void loadVersions(selectedEpisodeId);
    } else {
      setVersions([]);
      setDraft(null);
      setDurationReport(null);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedEpisodeId]);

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

  const savedContent = activeVersion?.content;
  const hasUnsavedChanges = draft !== null && JSON.stringify(draft) !== JSON.stringify(savedContent);

  function applyDraftChange(next: ScriptContentPayload) {
    if (busy) return;
    if (draft) {
      setUndoStack((prev) => [...prev.slice(-29), draft]);
      setRedoStack([]);
    }
    setDraft(next);
    scheduleDurationEstimate(next.scenes);
  }

  function handleUndo() {
    if (busy || undoStack.length === 0 || !draft) return;
    const prev = undoStack[undoStack.length - 1];
    setUndoStack((s) => s.slice(0, -1));
    setRedoStack((s) => [...s, draft]);
    setDraft(prev);
    scheduleDurationEstimate(prev.scenes);
  }

  function handleRedo() {
    if (busy || redoStack.length === 0 || !draft) return;
    const next = redoStack[redoStack.length - 1];
    setRedoStack((s) => s.slice(0, -1));
    setUndoStack((s) => [...s, draft]);
    setDraft(next);
    scheduleDurationEstimate(next.scenes);
  }

  async function handleGenerateFull() {
    if (!activeProject || !selectedEpisodeId) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const ver = await ipc.scriptGenerateEpisode({
        projectId: activeProject.id,
        episodeId: selectedEpisodeId,
      });
      setNotice(`已生成新剧本版本 v${ver.versionNumber}（旧版本完整保留）`);
      await loadVersions(selectedEpisodeId, ver.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleRegenerateScene(sceneNumber: number) {
    if (!activeProject || !selectedEpisodeId || !activeVersionId) return;
    setBusy(true);
    setError(null);
    try {
      const ver = await ipc.scriptRegenerateScene({
        projectId: activeProject.id,
        episodeId: selectedEpisodeId,
        baseVersionId: activeVersionId,
        sceneNumber,
      });
      setNotice(`场景 #${sceneNumber} 已重写并保存为新版本 v${ver.versionNumber}`);
      await loadVersions(selectedEpisodeId, ver.id);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveDraft() {
    if (!activeProject || !selectedEpisodeId || !draft) return;
    setBusy(true);
    setError(null);
    try {
      const saved = await ipc.scriptSaveDraft({
        projectId: activeProject.id,
        episodeId: selectedEpisodeId,
        versionId: activeVersionId,
        content: draft,
      });
      setNotice(`已保存剧本 v${saved.versionNumber}（后续分集已自动标记待重新校验）`);
      await loadVersions(selectedEpisodeId, saved.id);
      if (selectedSeasonId) {
        const eps = await ipc.episodeList(activeProject.id, selectedSeasonId);
        setEpisodes(eps);
      }
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleApprove() {
    if (!activeProject || !selectedEpisodeId || !activeVersionId || !draft) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      let versionId = activeVersionId;
      if (hasUnsavedChanges) {
        const saved = await ipc.scriptSaveDraft({
          projectId: activeProject.id,
          episodeId: selectedEpisodeId,
          versionId,
          content: draft,
        });
        versionId = saved.id;
        setActiveVersionId(saved.id);
        setVersions((list) => [saved, ...list.filter((version) => version.id !== saved.id)]
          .sort((a, b) => b.versionNumber - a.versionNumber));
        setDraft(saved.content);
        setNotice(`已保存剧本 v${saved.versionNumber}，等待批准`);
      }
      const approved = await ipc.scriptApproveVersion(
        activeProject.id,
        selectedEpisodeId,
        versionId
      );
      setNotice(`已批准剧本 v${approved.versionNumber}，并已生成供下一集衔接的连续性快照`);
      await loadVersions(selectedEpisodeId, approved.id);
      if (selectedSeasonId) {
        const eps = await ipc.episodeList(activeProject.id, selectedSeasonId);
        setEpisodes(eps);
      }
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleCompareLatestTwo() {
    if (!activeProject || versions.length < 2) return;
    setError(null);
    try {
      const diff = await ipc.scriptDiffVersions(
        activeProject.id,
        versions[1].id,
        versions[0].id
      );
      setDiffResult(diff);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  function updateScene(idx: number, patch: Partial<SceneItem>) {
    if (!draft) return;
    const scenes = draft.scenes.map((s, i) => (i === idx ? { ...s, ...patch } : s));
    applyDraftChange({ ...draft, scenes });
  }

  function moveScene(idx: number, delta: -1 | 1) {
    if (!draft) return;
    const target = idx + delta;
    if (target < 0 || target >= draft.scenes.length) return;
    const scenes = [...draft.scenes];
    const [moved] = scenes.splice(idx, 1);
    scenes.splice(target, 0, moved);
    const renumbered = scenes.map((s, i) => ({ ...s, sceneNumber: i + 1 }));
    applyDraftChange({ ...draft, scenes: renumbered });
  }

  function removeScene(idx: number) {
    if (!draft) return;
    const scenes = draft.scenes
      .filter((_, i) => i !== idx)
      .map((s, i) => ({ ...s, sceneNumber: i + 1 }));
    applyDraftChange({ ...draft, scenes });
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">AI 分集剧本工作台</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            基于防剧透 Context Pack 生成 60～180 秒漫剧剧本，支持多版本对比、精细时长估算与撤销恢复
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <Button size="sm" variant="outline" disabled={undoStack.length === 0} onClick={handleUndo}>
            <Undo2 className="h-3.5 w-3.5" />
          </Button>
          <Button size="sm" variant="outline" disabled={redoStack.length === 0} onClick={handleRedo}>
            <Redo2 className="h-3.5 w-3.5" />
          </Button>
          <Button
            size="sm"
            disabled={busy || !selectedEpisodeId}
            onClick={() => void handleGenerateFull()}
          >
            {busy ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Sparkles className="h-3.5 w-3.5" />
            )}
            AI 生成全集剧本
          </Button>
          {draft && (
            <>
              <Button size="sm" variant="secondary" disabled={busy} onClick={() => void handleSaveDraft()}>
                <Save className="h-3.5 w-3.5" />
                保存版本
              </Button>
              <Button size="sm" variant="outline" disabled={busy || !activeVersionId} onClick={() => void handleApprove()}>
                <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                {hasUnsavedChanges ? "保存并批准" : "批准定稿"}
              </Button>
            </>
          )}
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

      <div className="grid gap-4 lg:grid-cols-12">
        {/* Left Episode List */}
        <Card className="lg:col-span-3">
          <CardContent className="p-3 space-y-3 text-xs">
            <select
                  disabled={busy}
              value={selectedSeasonId ?? ""}
              onChange={(e) => setSelectedSeasonId(e.target.value)}
              className="h-8 w-full rounded-md border border-input bg-background px-2 text-xs"
            >
              {seasons.length === 0 && <option value="">暂无季度</option>}
              {seasons.map((s) => (
                <option key={s.id} value={s.id}>
                  第 {s.seasonNumber} 季：{s.title}
                </option>
              ))}
            </select>

            {episodes.length === 0 ? (
              <div className="py-10 text-center text-muted-foreground space-y-2">
                <p>暂无分集大纲</p>
                <Button size="sm" variant="outline" onClick={() => setActivePage("adaptation")}>
                  前往改编规划
                </Button>
              </div>
            ) : (
              <div className="max-h-[600px] overflow-y-auto space-y-1">
                {episodes.map((ep) => (
                  <button
                    key={ep.id}
                    type="button"
                    onClick={() => setSelectedEpisodeId(ep.id)}
                    className={`w-full rounded-md border p-2.5 text-left transition-colors ${
                      ep.id === selectedEpisodeId
                        ? "border-primary bg-primary/10"
                        : "border-transparent hover:bg-accent/40"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-1 font-medium">
                      <span className="truncate">
                        EP{String(ep.episodeNumber).padStart(3, "0")} {ep.title}
                      </span>
                      <span className="font-mono text-[10px] text-muted-foreground">
                        {ep.estimatedDuration}s
                      </span>
                    </div>
                    <div className="mt-1 flex flex-wrap gap-1">
                      {ep.approvedScriptVersionId && <Badge variant="success">已定稿</Badge>}
                      {ep.needsRevalidation && <Badge variant="warning">待重新校验</Badge>}
                    </div>
                  </button>
                ))}
              </div>
            )}
          </CardContent>
        </Card>

        {/* Right Multi-Version Script Editor */}
        <div className="lg:col-span-9 space-y-4">
          {/* Version & Duration Bar */}
          {versions.length > 0 && (
            <Card>
              <CardContent className="p-3.5 space-y-2.5 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <span className="text-muted-foreground">剧本版本：</span>
                    <select
                      disabled={busy}
                      value={activeVersionId ?? ""}
                      onChange={(e) => {
                        const chosen = versions.find((v) => v.id === e.target.value);
                        if (chosen) {
                          setActiveVersionId(chosen.id);
                          setDraft(chosen.content);
                          setDurationReport(chosen.durationReport);
                          setUndoStack([]);
                          setRedoStack([]);
                        }
                      }}
                      className="h-8 rounded-md border border-input bg-background px-2 text-xs"
                    >
                      {versions.map((v) => (
                        <option key={v.id} value={v.id}>
                          v{v.versionNumber} {v.isApproved ? "[已批准]" : "[草稿]"} ·{" "}
                          {v.durationReport.totalSecs}s {v.revisionNote ? `· ${v.revisionNote}` : ""}
                        </option>
                      ))}
                    </select>
                    {activeVersion?.isApproved && <Badge variant="success">已批准版本（编辑将自动分支）</Badge>}
                  </div>

                  {versions.length >= 2 && (
                    <Button size="sm" variant="outline" onClick={() => void handleCompareLatestTwo()}>
                      <FileDiff className="h-3.5 w-3.5" />
                      对比最近两版
                    </Button>
                  )}
                </div>

                {durationReport && (
                  <div className="space-y-1.5">
                    <div className="flex flex-wrap items-center gap-3">
                      <span className="inline-flex items-center gap-1 font-semibold">
                        <Clock className="h-3.5 w-3.5 text-primary" />
                        预计总时长：{durationReport.totalSecs} 秒
                      </span>
                      <Badge
                        variant={
                          durationReport.status === "ok"
                            ? "success"
                            : durationReport.status === "too_long"
                              ? "destructive"
                              : "warning"
                        }
                      >
                        {durationReport.status === "ok"
                          ? "时长合规 (60~180s)"
                          : durationReport.status === "too_long"
                            ? "超时 (>180s 建议拆集)"
                            : "时长不足 (<60s)"}
                      </Badge>
                      <span className="text-[11px] text-muted-foreground font-mono">
                        对白 {durationReport.dialogueSecs}s · 旁白 {durationReport.narrationSecs}s · 动作{" "}
                        {durationReport.actionSecs}s · 转场 {durationReport.transitionSecs}s · 停顿{" "}
                        {durationReport.pauseSecs}s
                      </span>
                    </div>
                    {durationReport.warnings.map((w, i) => (
                      <div key={i} className="flex items-center gap-1.5 text-amber-300 text-[11px]">
                        <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                        <span>{w}</span>
                      </div>
                    ))}
                  </div>
                )}
              </CardContent>
            </Card>
          )}

          {diffResult && (
            <Card className="border-primary/50">
              <CardContent className="p-3.5 text-xs space-y-2">
                <div className="flex items-center justify-between font-medium">
                  <span>
                    版本对比：v{diffResult.versionA} → v{diffResult.versionB}（时长变化{" "}
                    {diffResult.durationDeltaSecs >= 0 ? "+" : ""}
                    {diffResult.durationDeltaSecs}s）
                  </span>
                  <Button size="sm" variant="ghost" onClick={() => setDiffResult(null)}>
                    关闭
                  </Button>
                </div>
                <div className="space-y-1">
                  {diffResult.items.map((it) => (
                    <div key={it.sceneNumber} className="flex items-center gap-2 text-[11px]">
                      <Badge variant={it.status === "unchanged" ? "secondary" : "warning"}>
                        场景 #{it.sceneNumber} · {it.status}
                      </Badge>
                      <span className="truncate text-muted-foreground">
                        {it.summaryB || it.summaryA}
                      </span>
                    </div>
                  ))}
                </div>
              </CardContent>
            </Card>
          )}

          {!draft ? (
            <Card>
              <CardContent className="py-16 text-center text-xs text-muted-foreground space-y-3">
                <p>当前分集尚未生成剧本。</p>
                <p>点击上方“AI 生成全集剧本”，或手动创建空白场景开始创作。</p>
                {selectedEpisodeId && (
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={() => {
                      setDraft({
                        title: "新分集剧本",
                        synopsis: "",
                        endingHook: "",
                        scenes: [emptyScene(1)],
                      });
                    }}
                  >
                    <Plus className="h-3.5 w-3.5" />
                    手动新建空白剧本
                  </Button>
                )}
              </CardContent>
            </Card>
          ) : (
            <div className="space-y-3">
              <Card>
                <CardContent className="p-4 grid gap-3 md:grid-cols-2 text-xs">
                  <div className="space-y-1">
                    <label className="font-medium">本集标题</label>
                    <Input
                      value={draft.title}
                      onChange={(e) => applyDraftChange({ ...draft, title: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">结尾悬念</label>
                    <Input
                      value={draft.endingHook}
                      onChange={(e) => applyDraftChange({ ...draft, endingHook: e.target.value })}
                    />
                  </div>
                </CardContent>
              </Card>

              {draft.scenes.map((scene, idx) => (
                <Card key={idx}>
                  <CardContent className="p-4 space-y-3 text-xs">
                    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2">
                      <div className="flex items-center gap-2 font-semibold">
                        <span>场景 {String(scene.sceneNumber).padStart(2, "0")}</span>
                        <Badge variant="outline">约 {scene.estimatedDurationSecs}s</Badge>
                      </div>
                      <div className="flex items-center gap-1">
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={busy || !activeVersionId}
                          onClick={() => void handleRegenerateScene(scene.sceneNumber)}
                          title="单场景重新生成（创建新版本，不覆盖旧版）"
                        >
                          <RefreshCw className="h-3 w-3" />
                          重写本场
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={idx === 0}
                          onClick={() => moveScene(idx, -1)}
                        >
                          <ArrowUp className="h-3 w-3" />
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={idx === draft.scenes.length - 1}
                          onClick={() => moveScene(idx, 1)}
                        >
                          <ArrowDown className="h-3 w-3" />
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => removeScene(idx)}
                          title="删除场景"
                        >
                          <Trash2 className="h-3 w-3 text-red-400" />
                        </Button>
                      </div>
                    </div>

                    <div className="grid gap-2 md:grid-cols-3">
                      <Input
                        value={scene.location}
                        onChange={(e) => updateScene(idx, { location: e.target.value })}
                        placeholder="地点"
                      />
                      <Input
                        value={scene.timeDescription}
                        onChange={(e) => updateScene(idx, { timeDescription: e.target.value })}
                        placeholder="时间（如 黄昏 / 连续）"
                      />
                      <Input
                        value={scene.characters.join("、")}
                        onChange={(e) =>
                          updateScene(idx, {
                            characters: e.target.value
                              .split(/[、,，]/)
                              .map((s) => s.trim())
                              .filter(Boolean),
                          })
                        }
                        placeholder="出场人物（顿号分隔）"
                      />
                    </div>

                    {/* Stage 9: Character Visual ID & Look Binding */}
                    {visualChars.length > 0 && (
                      <div className="rounded border border-border/70 bg-background/40 p-2.5 space-y-2">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <span className="text-[11px] font-medium text-muted-foreground">
                            人物视觉与造型绑定（characterRefs）
                          </span>
                          <select
                            value=""
                            onChange={(e) => {
                              const cid = e.target.value;
                              if (!cid) return;
                              const ch = visualChars.find((v) => v.characterId === cid);
                              if (!ch) return;
                              const existing = scene.characterRefs ?? [];
                              if (existing.some((r) => r.characterId === cid)) return;
                              const nextRefs: SceneCharacterRef[] = [
                                ...existing,
                                {
                                  characterId: ch.characterId,
                                  characterName: ch.name,
                                  lookId: ch.defaultLookId ?? null,
                                },
                              ];
                              const nextNames = scene.characters.includes(ch.name)
                                ? scene.characters
                                : [...scene.characters, ch.name];
                              updateScene(idx, {
                                characters: nextNames,
                                characterRefs: nextRefs,
                              });
                              void ensureLooksLoaded(ch.characterId);
                            }}
                            className="h-7 rounded border border-input bg-background px-2 text-[11px]"
                          >
                            <option value="">+ 关联人物与造型...</option>
                            {visualChars.map((vc) => (
                              <option key={vc.characterId} value={vc.characterId}>
                                {vc.name}
                                {vc.defaultLookName ? `（默认：${vc.defaultLookName}）` : ""}
                              </option>
                            ))}
                          </select>
                        </div>
                        {(scene.characterRefs ?? []).length > 0 && (
                          <div className="flex flex-wrap gap-2">
                            {(scene.characterRefs ?? []).map((refItem, rIdx) => {
                              const charLooks = looksByChar[refItem.characterId] ?? [];
                              return (
                                <div
                                  key={refItem.characterId}
                                  className="flex items-center gap-1.5 rounded border border-border bg-card px-2 py-1 text-[11px]"
                                >
                                  <span className="font-medium">{refItem.characterName}</span>
                                  <select
                                    value={refItem.lookId ?? ""}
                                    onFocus={() => void ensureLooksLoaded(refItem.characterId)}
                                    onChange={(e) => {
                                      const nextRefs = [...(scene.characterRefs ?? [])];
                                      nextRefs[rIdx] = {
                                        ...refItem,
                                        lookId: e.target.value || null,
                                      };
                                      updateScene(idx, { characterRefs: nextRefs });
                                    }}
                                    className="h-6 rounded border border-input bg-background px-1.5 text-[11px]"
                                  >
                                    <option value="">默认造型</option>
                                    {charLooks.map((l) => (
                                      <option key={l.id} value={l.id}>
                                        {l.lookName}
                                      </option>
                                    ))}
                                  </select>
                                  <button
                                    type="button"
                                    className="text-muted-foreground hover:text-red-400"
                                    onClick={() => {
                                      const nextRefs = (scene.characterRefs ?? []).filter(
                                        (_, i) => i !== rIdx
                                      );
                                      updateScene(idx, { characterRefs: nextRefs });
                                    }}
                                    title="移除人物绑定"
                                  >
                                    ×
                                  </button>
                                </div>
                              );
                            })}
                          </div>
                        )}
                      </div>
                    )}

                    <div className="space-y-1">
                      <label className="text-[11px] text-muted-foreground">【画面描述】</label>
                      <Textarea
                        rows={2}
                        value={scene.sceneDescription}
                        onChange={(e) => updateScene(idx, { sceneDescription: e.target.value })}
                      />
                    </div>

                    <div className="space-y-1.5">
                      <div className="flex items-center justify-between">
                        <label className="text-[11px] text-muted-foreground">【对白】</label>
                        <button
                          type="button"
                          onClick={() =>
                            updateScene(idx, {
                              dialogues: [
                                ...scene.dialogues,
                                { character: "", line: "", emotion: "" },
                              ],
                            })
                          }
                          className="text-[11px] text-primary hover:underline"
                        >
                          + 添加对白
                        </button>
                      </div>
                      {scene.dialogues.map((d, di) => (
                        <div key={di} className="grid gap-2 md:grid-cols-12">
                          <Input
                            className="md:col-span-3"
                            value={d.character}
                            placeholder="人物"
                            onChange={(e) => {
                              const nextD = scene.dialogues.map((item, j) =>
                                j === di ? { ...item, character: e.target.value } : item
                              );
                              updateScene(idx, { dialogues: nextD });
                            }}
                          />
                          <Input
                            className="md:col-span-7"
                            value={d.line}
                            placeholder="台词内容"
                            onChange={(e) => {
                              const nextD = scene.dialogues.map((item, j) =>
                                j === di ? { ...item, line: e.target.value } : item
                              );
                              updateScene(idx, { dialogues: nextD });
                            }}
                          />
                          <Input
                            className="md:col-span-2"
                            value={d.emotion}
                            placeholder="情绪"
                            onChange={(e) => {
                              const nextD = scene.dialogues.map((item, j) =>
                                j === di ? { ...item, emotion: e.target.value } : item
                              );
                              updateScene(idx, { dialogues: nextD });
                            }}
                          />
                        </div>
                      ))}
                    </div>

                    <div className="grid gap-2 md:grid-cols-3">
                      <Input
                        value={scene.soundEffects.join("、")}
                        onChange={(e) =>
                          updateScene(idx, {
                            soundEffects: e.target.value
                              .split(/[、,，]/)
                              .map((s) => s.trim())
                              .filter(Boolean),
                          })
                        }
                        placeholder="音效提示（顿号分隔）"
                      />
                      <Input
                        value={scene.transition}
                        onChange={(e) => updateScene(idx, { transition: e.target.value })}
                        placeholder="转场（如 切至 / 黑屏）"
                      />
                      <Input
                        type="number"
                        step="0.5"
                        value={scene.pauseSecs}
                        onChange={(e) => updateScene(idx, { pauseSecs: Number(e.target.value) })}
                        placeholder="情绪停顿秒数"
                      />
                    </div>
                  </CardContent>
                </Card>
              ))}

              <Button
                size="sm"
                variant="outline"
                onClick={() =>
                  applyDraftChange({
                    ...draft,
                    scenes: [...draft.scenes, emptyScene(draft.scenes.length + 1)],
                  })
                }
              >
                <Plus className="h-3.5 w-3.5" />
                新增场景
              </Button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
