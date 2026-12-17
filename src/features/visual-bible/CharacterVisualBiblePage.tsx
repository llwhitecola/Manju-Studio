import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  CheckCircle2,
  Download,
  Image as ImageIcon,
  Layers,
  Loader2,
  Lock,
  Palette,
  RefreshCw,
  Search,
  Sparkles,
  User,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  CharacterVisualAssetDto,
  CharacterVisualLookDto,
  CharacterVisualOverviewItem,
  CharacterVisualProfileDto,
  CharacterVisualRevisionDto,
} from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";
import { VISUAL_STATUS_META } from "@/features/visual-bible/constants";
import { VisualProfileEditor } from "@/features/visual-bible/components/VisualProfileEditor";
import { CharacterLookManager } from "@/features/visual-bible/components/CharacterLookManager";
import { CharacterAssetGallery } from "@/features/visual-bible/components/CharacterAssetGallery";
import { VisualPromptPanel } from "@/features/visual-bible/components/VisualPromptPanel";
import { VisualRevisionHistory } from "@/features/visual-bible/components/VisualRevisionHistory";

type DetailTab = "profile" | "looks" | "assets" | "prompts" | "revisions";
type SortMode = "first_chapter" | "updated_at";

export function CharacterVisualBiblePage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [items, setItems] = useState<CharacterVisualOverviewItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [query, setQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState("all");
  const [sortMode, setSortMode] = useState<SortMode>("first_chapter");
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [batchBusy, setBatchBusy] = useState(false);

  // Detail view state
  const [activeCharId, setActiveCharId] = useState<string | null>(null);
  const [detailTab, setDetailTab] = useState<DetailTab>("profile");
  const [profile, setProfile] = useState<CharacterVisualProfileDto | null>(null);
  const [looks, setLooks] = useState<CharacterVisualLookDto[]>([]);
  const [assets, setAssets] = useState<CharacterVisualAssetDto[]>([]);
  const [revisions, setRevisions] = useState<CharacterVisualRevisionDto[]>([]);

  async function loadOverview() {
    if (!activeProject) return;
    setLoading(true);
    setError(null);
    try {
      const list = await ipc.visualProfileList(activeProject.id);
      setItems(list);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setLoading(false);
    }
  }

  async function loadCharacterDetail(characterId: string) {
    if (!activeProject) return;
    setError(null);
    try {
      const [p, l, a, r] = await Promise.all([
        ipc.visualProfileGet(activeProject.id, characterId),
        ipc.visualLookList(activeProject.id, characterId),
        ipc.visualAssetList(activeProject.id, characterId, null),
        ipc.visualRevisionList(activeProject.id, characterId),
      ]);
      setProfile(p);
      setLooks(l);
      setAssets(a);
      setRevisions(r);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  useEffect(() => {
    setActiveCharId(null);
    setSelectedIds([]);
    void loadOverview();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject?.id]);

  const filteredItems = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = items.filter((item) => {
      if (statusFilter !== "all" && item.visualStatus !== statusFilter) return false;
      if (!q) return true;
      return (
        item.name.toLowerCase().includes(q) ||
        (item.identity ?? "").toLowerCase().includes(q) ||
        item.aliases.some((a) => a.toLowerCase().includes(q))
      );
    });
    if (sortMode === "updated_at") {
      return [...filtered].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
    }
    return [...filtered].sort(
      (a, b) => (a.firstChapterNumber ?? 999999) - (b.firstChapterNumber ?? 999999)
    );
  }, [items, query, statusFilter, sortMode]);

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

  async function openCharacter(characterId: string) {
    setActiveCharId(characterId);
    setDetailTab("profile");
    setNotice(null);
    setError(null);
    await loadCharacterDetail(characterId);
  }

  function toggleSelect(characterId: string) {
    setSelectedIds((prev) =>
      prev.includes(characterId) ? prev.filter((id) => id !== characterId) : [...prev, characterId]
    );
  }

  async function handleBatchAiExtract() {
    if (!activeProject || selectedIds.length === 0) return;
    setBatchBusy(true);
    setError(null);
    setNotice(null);
    try {
      let okCount = 0;
      for (const cid of selectedIds) {
        await ipc.visualProfileAiExtract(activeProject.id, cid);
        okCount += 1;
      }
      setNotice(
        `已完成 ${okCount} 个人物的 AI 视觉文字提取（已锁定/已确认档案未覆盖，仅记录修订建议）`
      );
      setSelectedIds([]);
      await loadOverview();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBatchBusy(false);
    }
  }

  async function handleSingleAiExtract(characterId: string) {
    if (!activeProject) return;
    setBatchBusy(true);
    setError(null);
    setNotice(null);
    try {
      await ipc.visualProfileAiExtract(activeProject.id, characterId);
      setNotice("AI 视觉文字提取完成（若档案已锁定/已确认，建议已保存在「历史版本」中供审核）");
      await loadCharacterDetail(characterId);
      await loadOverview();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBatchBusy(false);
    }
  }

  async function handleBatchApprove() {
    if (!activeProject || selectedIds.length === 0) return;
    setBatchBusy(true);
    setError(null);
    try {
      let okCount = 0;
      for (const cid of selectedIds) {
        const item = items.find((i) => i.characterId === cid);
        if (!item?.hasVisualProfile) continue;
        await ipc.visualProfileApprove(activeProject.id, cid, "approved");
        okCount += 1;
      }
      setNotice(`已批量确认 ${okCount} 个人物视觉档案（未建立视觉档案的人物已自动跳过）`);
      setSelectedIds([]);
      await loadOverview();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBatchBusy(false);
    }
  }

  async function handleBatchExport(format: "zip" | "json" | "markdown") {
    if (!activeProject) return;
    setBatchBusy(true);
    setError(null);
    try {
      const res = await ipc.visualPackExport({
        projectId: activeProject.id,
        characterIds: selectedIds.length > 0 ? selectedIds : null,
        format,
        includeAssets: format === "zip",
      });
      setNotice(
        `已导出 ${res.characterCount} 个人物（${res.lookCount} 套造型，${res.assetCount} 张图）至：${res.outputPath}`
      );
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBatchBusy(false);
    }
  }

  const activeChar = items.find((i) => i.characterId === activeCharId) ?? null;

  // Detail View
  if (activeChar) {
    return (
      <div className="space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <Button
              size="sm"
              variant="outline"
              onClick={() => {
                setActiveCharId(null);
                void loadOverview();
              }}
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              返回人物视觉总览
            </Button>
            <div>
              <h1 className="text-lg font-semibold tracking-tight">
                {activeChar.name} — 人物视觉设定档案
              </h1>
              <p className="text-xs text-muted-foreground">
                {activeChar.identity ?? "未定身份"} · {looks.length} 套造型 · {assets.length} 张参考图
              </p>
            </div>
          </div>
            <div className="flex flex-wrap gap-1.5">
              <Button
                size="sm"
                variant="secondary"
                disabled={batchBusy}
                onClick={() => void handleSingleAiExtract(activeChar.characterId)}
              >
                {batchBusy ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" />
                )}
                AI 提取视觉信息
              </Button>
              {(
              [
                ["profile", "基础视觉"],
                ["looks", `造型管理 (${looks.length})`],
                ["assets", `参考图片 (${assets.length})`],
                ["prompts", "视觉描述与导出"],
                ["revisions", `历史版本 (${revisions.length})`],
              ] as const
            ).map(([tab, label]) => (
              <Button
                key={tab}
                size="sm"
                variant={detailTab === tab ? "default" : "outline"}
                onClick={() => setDetailTab(tab)}
              >
                {label}
              </Button>
            ))}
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

        {detailTab === "profile" && (
          <VisualProfileEditor
            projectId={activeProject.id}
            character={activeChar}
            profile={profile}
            onSaved={async () => {
              await loadCharacterDetail(activeChar.characterId);
              await loadOverview();
            }}
            onError={setError}
            onNotice={setNotice}
          />
        )}
        {detailTab === "looks" && (
          <CharacterLookManager
            projectId={activeProject.id}
            characterId={activeChar.characterId}
            profile={profile}
            looks={looks}
            onRefresh={async () => {
              await loadCharacterDetail(activeChar.characterId);
              await loadOverview();
            }}
            onError={setError}
            onNotice={setNotice}
          />
        )}
        {detailTab === "assets" && (
          <CharacterAssetGallery
            projectId={activeProject.id}
            characterId={activeChar.characterId}
            looks={looks}
            assets={assets}
            onRefresh={async () => {
              await loadCharacterDetail(activeChar.characterId);
              await loadOverview();
            }}
            onError={setError}
            onNotice={setNotice}
          />
        )}
        {detailTab === "prompts" && (
          <VisualPromptPanel
            projectId={activeProject.id}
            characterId={activeChar.characterId}
            profile={profile}
            looks={looks}
            onError={setError}
            onNotice={setNotice}
          />
        )}
        {detailTab === "revisions" && (
          <VisualRevisionHistory
            projectId={activeProject.id}
            revisions={revisions}
            onRestored={async () => {
              await loadCharacterDetail(activeChar.characterId);
              await loadOverview();
            }}
            onError={setError}
            onNotice={setNotice}
          />
        )}
      </div>
    );
  }

  // Overview View
  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="flex items-center gap-2 text-xl font-semibold tracking-tight">
            <Palette className="h-5 w-5 text-primary" />
            人物视觉设定库（Character Visual Bible）
          </h1>
          <p className="mt-1 text-xs text-muted-foreground">
            基于现有小说人物 ID 关联管理固定视觉锚点、多时期造型、本地参考图片与标准化漫剧素材包导出（不调用 AI 绘图）
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {selectedIds.length > 0 && (
            <>
              <Button size="sm" disabled={batchBusy} onClick={() => void handleBatchAiExtract()}>
                {batchBusy ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" />
                )}
                批量 AI 提取 ({selectedIds.length})
              </Button>
              <Button size="sm" variant="secondary" disabled={batchBusy} onClick={() => void handleBatchApprove()}>
                <CheckCircle2 className="h-3.5 w-3.5" />
                批量确认 ({selectedIds.length})
              </Button>
            </>
          )}
          <Button size="sm" variant="secondary" disabled={batchBusy} onClick={() => void handleBatchExport("zip")}>
            <Download className="h-3.5 w-3.5" />
            {selectedIds.length > 0 ? `导出所选 ZIP (${selectedIds.length})` : "导出全员 ZIP 素材包"}
          </Button>
          <Button size="sm" variant="outline" disabled={loading} onClick={() => void loadOverview()}>
            <RefreshCw className="h-3.5 w-3.5" />
            刷新
          </Button>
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

      {/* Search & Filter Bar */}
      <Card>
        <CardContent className="flex flex-wrap items-center justify-between gap-3 py-3 text-xs">
          <div className="relative flex-1 min-w-[200px]">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-muted-foreground" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="按人物姓名、别名或身份搜索..."
              className="h-8 w-full rounded-md border border-border bg-background pl-8 pr-2 text-xs"
            />
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value)}
              className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
            >
              <option value="all">全部状态（{items.length}）</option>
              <option value="not_created">未建立视觉档案</option>
              <option value="incomplete">待完善</option>
              <option value="pending">待审核</option>
              <option value="approved">已确认</option>
              <option value="modified">已人工修改</option>
              <option value="conflict">存在冲突</option>
            </select>
            <select
              value={sortMode}
              onChange={(e) => setSortMode(e.target.value as SortMode)}
              className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
            >
              <option value="first_chapter">按首次出场章节排序</option>
              <option value="updated_at">按最近修改时间排序</option>
            </select>
          </div>
        </CardContent>
      </Card>

      {/* Character Cards Grid */}
      {filteredItems.length === 0 ? (
        <Card>
          <CardContent className="py-12 text-center text-xs text-muted-foreground">
            {items.length === 0
              ? "当前项目尚未提取任何人物。请先在「小说分析」或「小说圣经」中建立人物档案。"
              : "当前筛选条件下暂无匹配人物。"}
          </CardContent>
        </Card>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {filteredItems.map((item) => {
            const stMeta =
              VISUAL_STATUS_META[item.visualStatus] ?? VISUAL_STATUS_META.not_created;
            const checked = selectedIds.includes(item.characterId);
            return (
              <Card
                key={item.characterId}
                className="flex flex-col justify-between transition-colors hover:border-primary/50"
              >
                <CardHeader className="pb-2">
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex items-center gap-2.5 min-w-0">
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() => toggleSelect(item.characterId)}
                        className="accent-primary"
                        aria-label={`选择 ${item.name}`}
                      />
                      <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-secondary text-muted-foreground">
                        <User className="h-4 w-4" />
                      </div>
                      <div className="min-w-0">
                        <CardTitle className="truncate text-sm">{item.name}</CardTitle>
                        <CardDescription className="truncate text-[11px]">
                          {item.identity ?? "未定身份"}
                          {item.apparentAge ? ` · 外观 ${item.apparentAge}` : ""}
                        </CardDescription>
                      </div>
                    </div>
                    <Badge variant={stMeta.variant} className="shrink-0 text-[10px]">
                      {stMeta.label}
                    </Badge>
                  </div>
                </CardHeader>
                <CardContent className="space-y-2.5 text-xs">
                  <div className="flex flex-wrap items-center gap-3 text-[11px] text-muted-foreground">
                    <span className="flex items-center gap-1">
                      <Layers className="h-3 w-3" />
                      造型 {item.lookCount}
                    </span>
                    <span className="flex items-center gap-1">
                      <ImageIcon className="h-3 w-3" />
                      参考图 {item.assetCount}
                    </span>
                    {item.defaultLookName && (
                      <span className="truncate">默认：{item.defaultLookName}</span>
                    )}
                    {item.isLocked && (
                      <span className="flex items-center gap-0.5 text-amber-300">
                        <Lock className="h-3 w-3" />
                        已锁
                      </span>
                    )}
                  </div>
                  <div className="space-y-1">
                    <div className="flex justify-between text-[10px] text-muted-foreground">
                      <span>完成度 {item.completionPercent}%</span>
                      <span>更新于 {formatIsoTime(item.updatedAt)}</span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-secondary">
                      <div
                        className="h-full bg-primary transition-all"
                        style={{ width: `${item.completionPercent}%` }}
                      />
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant={item.hasVisualProfile ? "secondary" : "outline"}
                    className="w-full"
                    onClick={() => void openCharacter(item.characterId)}
                  >
                    {item.hasVisualProfile ? "管理视觉设定与造型" : "建立视觉档案"}
                  </Button>
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
