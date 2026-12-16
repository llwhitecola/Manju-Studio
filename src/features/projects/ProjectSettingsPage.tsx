import { useEffect, useRef, useState } from "react";
import { Archive, ArchiveRestore, CheckCircle2, FolderTree, Save, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input, Textarea } from "@/components/ui/input";
import { FIDELITY_LABELS, type FidelityLevel } from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

export function ProjectSettingsPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const updateProject = useAppStore((s) => s.updateProject);
  const toggleArchiveProject = useAppStore((s) => s.toggleArchiveProject);
  const deleteProject = useAppStore((s) => s.deleteProject);
  const setActivePage = useAppStore((s) => s.setActivePage);
  const savingState = useAppStore((s) => s.savingState);

  const [name, setName] = useState("");
  const [sourceTitle, setSourceTitle] = useState("");
  const [description, setDescription] = useState("");
  const [adaptationType, setAdaptationType] = useState("AI 动漫漫剧");
  const [targetDuration, setTargetDuration] = useState(120);
  const [fidelityLevel, setFidelityLevel] = useState<FidelityLevel>("faithful");
  const [narrativeStyle, setNarrativeStyle] = useState("连续剧集");
  const [pacing, setPacing] = useState("中快节奏");
  const [autosaveEnabled, setAutosaveEnabled] = useState(true);
  const [dirty, setDirty] = useState(false);

  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);
  const [confirmName, setConfirmName] = useState("");

  const loadedProjectIdRef = useRef<string | null>(null);

  useEffect(() => {
    if (!activeProject) {
      loadedProjectIdRef.current = null;
      return;
    }
    if (loadedProjectIdRef.current !== activeProject.id) {
      loadedProjectIdRef.current = activeProject.id;
      setName(activeProject.name);
      setSourceTitle(activeProject.sourceTitle);
      setDescription(activeProject.description);
      setAdaptationType(activeProject.adaptationType);
      setTargetDuration(activeProject.targetEpisodeDuration);
      setFidelityLevel(activeProject.fidelityLevel);
      setNarrativeStyle(activeProject.narrativeStyle);
      setPacing(activeProject.pacing);
      setDirty(false);
      setConfirmDeleteOpen(false);
      setConfirmName("");
    }
  }, [activeProject]);

  // Debounced autosave to SQLite when enabled and form is valid
  useEffect(() => {
    if (!activeProject || !autosaveEnabled || !dirty) return;
    if (!name.trim() || targetDuration < 60 || targetDuration > 180) return;

    const timer = window.setTimeout(() => {
      void updateProject({
        id: activeProject.id,
        name: name.trim(),
        sourceTitle: sourceTitle.trim(),
        description: description.trim(),
        adaptationType: adaptationType.trim(),
        targetEpisodeDuration: targetDuration,
        fidelityLevel,
        narrativeStyle: narrativeStyle.trim(),
        pacing: pacing.trim(),
      }).then((res) => {
        if (res) setDirty(false);
      });
    }, 800);

    return () => window.clearTimeout(timer);
  }, [
    activeProject,
    autosaveEnabled,
    dirty,
    name,
    sourceTitle,
    description,
    adaptationType,
    targetDuration,
    fidelityLevel,
    narrativeStyle,
    pacing,
    updateProject,
  ]);

  if (!activeProject) {
    return (
      <Card>
        <CardContent className="flex flex-col items-center justify-center py-16 text-center">
          <p className="text-sm font-medium">当前未选中任何项目</p>
          <p className="mt-1 text-xs text-muted-foreground">
            请先在项目列表中选择一个项目，或新建一个本地改编项目
          </p>
          <Button className="mt-4" size="sm" onClick={() => setActivePage("projects")}>
            前往项目列表
          </Button>
        </CardContent>
      </Card>
    );
  }

  async function handleManualSave(e: React.FormEvent) {
    e.preventDefault();
    if (!activeProject) return;
    const res = await updateProject({
      id: activeProject.id,
      name: name.trim(),
      sourceTitle: sourceTitle.trim(),
      description: description.trim(),
      adaptationType: adaptationType.trim(),
      targetEpisodeDuration: targetDuration,
      fidelityLevel,
      narrativeStyle: narrativeStyle.trim(),
      pacing: pacing.trim(),
    });
    if (res) setDirty(false);
  }

  async function handleConfirmDelete() {
    if (!activeProject) return;
    const ok = await deleteProject(activeProject.id, confirmName);
    if (ok) {
      setConfirmDeleteOpen(false);
      setActivePage("projects");
    }
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-semibold tracking-tight">{activeProject.name}</h1>
            <Badge variant={activeProject.status === "active" ? "success" : "secondary"}>
              {activeProject.status === "active" ? "进行中" : "已归档"}
            </Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            项目 ID：<span className="font-mono">{activeProject.id}</span> · 创建于{" "}
            {formatIsoTime(activeProject.createdAt)} · 最后保存{" "}
            {formatIsoTime(activeProject.updatedAt)}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <label className="flex items-center gap-2 text-xs text-muted-foreground">
            <input
              type="checkbox"
              checked={autosaveEnabled}
              onChange={(e) => setAutosaveEnabled(e.target.checked)}
              className="rounded border-border accent-primary"
            />
            自动保存
          </label>
          <Button
            variant="outline"
            size="sm"
            onClick={() =>
              void toggleArchiveProject(activeProject.id, activeProject.status === "active")
            }
          >
            {activeProject.status === "active" ? (
              <>
                <Archive className="h-3.5 w-3.5" />
                归档项目
              </>
            ) : (
              <>
                <ArchiveRestore className="h-3.5 w-3.5" />
                恢复活跃
              </>
            )}
          </Button>
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>原著章节</CardDescription>
            <CardTitle className="text-xl">{activeProject.chapterCount}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">Stage 2 导入后统计</CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>人物档案</CardDescription>
            <CardTitle className="text-xl">{activeProject.characterCount}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">Stage 4 圣经统计</CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>分集大纲</CardDescription>
            <CardTitle className="text-xl">{activeProject.episodeCount}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">Stage 5 改编统计</CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>持久化任务</CardDescription>
            <CardTitle className="text-xl">{activeProject.jobCount}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">project.db jobs 表</CardContent>
        </Card>
      </div>

      <div className="grid gap-6 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>项目基础与改编配置</CardTitle>
            <CardDescription>
              所有修改均经 Rust 端校验后原子写入独立 project.db 与 app.db 索引
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={handleManualSave} className="space-y-4">
              <div className="grid gap-4 md:grid-cols-2">
                <div className="space-y-1.5">
                  <label className="text-xs font-medium">项目名称 *</label>
                  <Input
                    value={name}
                    onChange={(e) => {
                      setName(e.target.value);
                      setDirty(true);
                    }}
                  />
                </div>
                <div className="space-y-1.5">
                  <label className="text-xs font-medium">原著书名</label>
                  <Input
                    value={sourceTitle}
                    onChange={(e) => {
                      setSourceTitle(e.target.value);
                      setDirty(true);
                    }}
                  />
                </div>
              </div>

              <div className="space-y-1.5">
                <label className="text-xs font-medium">项目简介</label>
                <Textarea
                  value={description}
                  rows={3}
                  onChange={(e) => {
                    setDescription(e.target.value);
                    setDirty(true);
                  }}
                />
              </div>

              <div className="grid gap-4 md:grid-cols-3">
                <div className="space-y-1.5">
                  <label className="text-xs font-medium">改编类型</label>
                  <Input
                    value={adaptationType}
                    onChange={(e) => {
                      setAdaptationType(e.target.value);
                      setDirty(true);
                    }}
                  />
                </div>
                <div className="space-y-1.5">
                  <label className="text-xs font-medium">目标单集时长（60～180 秒）</label>
                  <Input
                    type="number"
                    min={60}
                    max={180}
                    value={targetDuration}
                    onChange={(e) => {
                      setTargetDuration(Number(e.target.value));
                      setDirty(true);
                    }}
                  />
                </div>
                <div className="space-y-1.5">
                  <label className="text-xs font-medium">原著还原程度</label>
                  <select
                    value={fidelityLevel}
                    onChange={(e) => {
                      setFidelityLevel(e.target.value as FidelityLevel);
                      setDirty(true);
                    }}
                    className="flex h-9 w-full rounded-md border border-input bg-background px-3 py-1 text-sm text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  >
                    {(Object.keys(FIDELITY_LABELS) as FidelityLevel[]).map((k) => (
                      <option key={k} value={k}>
                        {FIDELITY_LABELS[k]}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="grid gap-4 md:grid-cols-2">
                <div className="space-y-1.5">
                  <label className="text-xs font-medium">叙事方式</label>
                  <Input
                    value={narrativeStyle}
                    onChange={(e) => {
                      setNarrativeStyle(e.target.value);
                      setDirty(true);
                    }}
                  />
                </div>
                <div className="space-y-1.5">
                  <label className="text-xs font-medium">叙事节奏</label>
                  <Input
                    value={pacing}
                    onChange={(e) => {
                      setPacing(e.target.value);
                      setDirty(true);
                    }}
                  />
                </div>
              </div>

              <div className="flex items-center justify-between pt-2">
                <span className="text-xs text-muted-foreground">
                  {savingState === "saving"
                    ? "正在保存到 SQLite..."
                    : dirty
                      ? "有未保存修改"
                      : "所有更改已持久化至 project.db"}
                </span>
                <Button type="submit" disabled={savingState === "saving"}>
                  <Save className="h-4 w-4" />
                  立即保存
                </Button>
              </div>
            </form>
          </CardContent>
        </Card>

        <div className="space-y-4">
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2 text-sm">
                <FolderTree className="h-4 w-4 text-primary" />
                本地目录与数据库健康状态
              </CardTitle>
            </CardHeader>
            <CardContent className="space-y-3 text-xs">
              <div className="rounded bg-background/70 p-2.5 font-mono text-[11px] break-all text-muted-foreground">
                {activeProject.rootPath}
              </div>

              <div className="flex items-center justify-between">
                <span>独立 project.db</span>
                <Badge variant={activeProject.directoryHealth.projectDbExists ? "success" : "destructive"}>
                  {activeProject.directoryHealth.projectDbExists ? "正常" : "缺失"}
                </Badge>
              </div>

              <div className="space-y-1.5">
                <p className="text-muted-foreground">标准子目录（8/8）：</p>
                <div className="flex flex-wrap gap-1.5">
                  {activeProject.directoryHealth.existingSubdirs.map((d) => (
                    <span
                      key={d}
                      className="inline-flex items-center gap-1 rounded bg-secondary px-2 py-0.5 font-mono text-[11px]"
                    >
                      <CheckCircle2 className="h-3 w-3 text-emerald-400" />
                      {d}/
                    </span>
                  ))}
                </div>
              </div>
            </CardContent>
          </Card>

          <Card className="border-destructive/30">
            <CardHeader>
              <CardTitle className="text-sm text-red-300">危险操作区</CardTitle>
              <CardDescription>
                删除项目将移除项目目录与数据库。旧版项目内的备份会先迁移到独立 Backups 目录。请输入项目名称确认删除。
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              {!confirmDeleteOpen ? (
                <Button
                  variant="destructive"
                  size="sm"
                  className="w-full"
                  onClick={() => setConfirmDeleteOpen(true)}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  删除该项目
                </Button>
              ) : (
                <div className="space-y-2">
                  <p className="text-xs text-red-200">
                    请输入项目名称 <span className="font-semibold">{activeProject.name}</span> 确认删除：
                  </p>
                  <Input
                    value={confirmName}
                    onChange={(e) => setConfirmName(e.target.value)}
                    placeholder={activeProject.name}
                  />
                  <div className="flex gap-2">
                    <Button
                      variant="outline"
                      size="sm"
                      className="flex-1"
                      onClick={() => {
                        setConfirmDeleteOpen(false);
                        setConfirmName("");
                      }}
                    >
                      取消
                    </Button>
                    <Button
                      variant="destructive"
                      size="sm"
                      className="flex-1"
                      disabled={confirmName.trim() !== activeProject.name}
                      onClick={() => void handleConfirmDelete()}
                    >
                      确认永久删除
                    </Button>
                  </div>
                </div>
              )}
            </CardContent>
          </Card>
        </div>
      </div>
    </div>
  );
}
