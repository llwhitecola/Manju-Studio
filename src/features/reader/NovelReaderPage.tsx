import { useEffect, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  EyeOff,
  Merge,
  Pencil,
  Plus,
  Scissors,
  Search,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input, Textarea } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  ChapterSegmentsPage,
  ChapterSummaryDto,
  SearchHitDto,
} from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

export function NovelReaderPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const setActivePage = useAppStore((s) => s.setActivePage);
  const readerJumpTarget = useAppStore((s) => s.readerJumpTarget);
  const clearReaderJumpTarget = useAppStore((s) => s.clearReaderJumpTarget);

  const [chapters, setChapters] = useState<ChapterSummaryDto[]>([]);
  const [selectedChapterId, setSelectedChapterId] = useState<string | null>(null);
  const [pageData, setPageData] = useState<ChapterSegmentsPage | null>(null);
  const [segOffset, setSegOffset] = useState(0);
  const [highlightSegmentId, setHighlightSegmentId] = useState<string | null>(null);

  const [searchQuery, setSearchQuery] = useState("");
  const [searchHits, setSearchHits] = useState<SearchHitDto[] | null>(null);
  const [searching, setSearching] = useState(false);

  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameText, setRenameText] = useState("");
  const [creatingChapter, setCreatingChapter] = useState(false);
  const [newChapTitle, setNewChapTitle] = useState("");
  const [newChapContent, setNewChapContent] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  const pageSize = 80;

  async function loadChapters(selectId?: string | null, preserveOffset = false) {
    if (!activeProject) return;
    try {
      const list = await ipc.chapterList(activeProject.id);
      setChapters(list);
      const pendingJump = useAppStore.getState().readerJumpTarget;
      if (!selectId && pendingJump && list.some((c) => c.id === pendingJump.chapterId)) {
        setSelectedChapterId(pendingJump.chapterId);
        setSegOffset(Math.floor(pendingJump.segmentIndex / pageSize) * pageSize);
        setHighlightSegmentId(pendingJump.segmentId);
        clearReaderJumpTarget();
        return;
      }
      const nextId =
        selectId && list.some((c) => c.id === selectId)
          ? selectId
          : list[0]?.id ?? null;
      setSelectedChapterId(nextId);
      if (!preserveOffset) {
        setSegOffset(0);
      }
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  useEffect(() => {
    setChapters([]);
    setSelectedChapterId(null);
    setPageData(null);
    setSearchHits(null);
    if (activeProject) {
      void loadChapters();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject?.id]);

  useEffect(() => {
    if (!readerJumpTarget || chapters.length === 0) return;
    setSelectedChapterId(readerJumpTarget.chapterId);
    setSegOffset(Math.floor(readerJumpTarget.segmentIndex / pageSize) * pageSize);
    setHighlightSegmentId(readerJumpTarget.segmentId);
    clearReaderJumpTarget();
  }, [readerJumpTarget, chapters.length, clearReaderJumpTarget]);

  useEffect(() => {
    if (!activeProject || !selectedChapterId) {
      setPageData(null);
      return;
    }
    let cancelled = false;
    void ipc
      .chapterGetSegments(activeProject.id, selectedChapterId, segOffset, pageSize)
      .then((res) => {
        if (!cancelled) setPageData(res);
      })
      .catch((err) => {
        if (!cancelled) {
          setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [activeProject, selectedChapterId, segOffset]);

  if (!activeProject) {
    return (
      <Card>
        <CardContent className="flex flex-col items-center justify-center py-16 text-center">
          <p className="text-sm font-medium">请先选择一个项目</p>
          <Button className="mt-4" size="sm" onClick={() => setActivePage("projects")}>
            前往项目管理
          </Button>
        </CardContent>
      </Card>
    );
  }

  async function handleSearch(e: React.FormEvent) {
    e.preventDefault();
    if (!activeProject || !searchQuery.trim()) {
      setSearchHits(null);
      return;
    }
    setSearching(true);
    setLocalError(null);
    try {
      const hits = await ipc.novelSearch(activeProject.id, searchQuery.trim(), null, 50);
      setSearchHits(hits);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSearching(false);
    }
  }

  function jumpToHit(hit: SearchHitDto) {
    const targetOffset = Math.floor(hit.segmentIndex / pageSize) * pageSize;
    setSelectedChapterId(hit.chapterId);
    setSegOffset(targetOffset);
    setHighlightSegmentId(hit.segmentId);
  }

  async function handleRenameSubmit(chapId: string) {
    if (!activeProject || !renameText.trim()) return;
    setLocalError(null);
    try {
      await ipc.chapterRename(activeProject.id, chapId, renameText.trim());
      setRenamingId(null);
      await loadChapters(chapId);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleToggleIgnore(chap: ChapterSummaryDto) {
    if (!activeProject) return;
    try {
      await ipc.chapterToggleIgnore(activeProject.id, chap.id, !chap.isIgnored);
      await loadChapters(selectedChapterId);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleMove(idx: number, delta: -1 | 1) {
    if (!activeProject) return;
    const target = idx + delta;
    if (target < 0 || target >= chapters.length) return;
    const next = [...chapters];
    const [moved] = next.splice(idx, 1);
    next.splice(target, 0, moved);
    const docId = moved.documentId;
    try {
      const updated = await ipc.chapterReorder(
        activeProject.id,
        docId,
        next.map((c) => c.id)
      );
      setChapters(updated);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleMergeWithNext(idx: number) {
    if (!activeProject || idx + 1 >= chapters.length) return;
    const a = chapters[idx];
    const b = chapters[idx + 1];
    try {
      const merged = await ipc.chapterMerge({
        projectId: activeProject.id,
        firstChapterId: a.id,
        secondChapterId: b.id,
      });
      await loadChapters(merged.id);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleSplitAtSegment(segmentIndex: number) {
    if (!activeProject || !pageData) return;
    if (segmentIndex <= 0) return;
    try {
      const created = await ipc.chapterSplit({
        projectId: activeProject.id,
        chapterId: pageData.chapter.id,
        splitSegmentIndex: segmentIndex,
        newTitle: `${pageData.chapter.title}（拆分页）`,
      });
      await loadChapters(created.id);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleCreateManualChapter(e: React.FormEvent) {
    e.preventDefault();
    if (!activeProject || chapters.length === 0) return;
    if (!newChapTitle.trim() || !newChapContent.trim()) return;
    try {
      const created = await ipc.chapterCreate({
        projectId: activeProject.id,
        documentId: chapters[0].documentId,
        title: newChapTitle.trim(),
        content: newChapContent.trim(),
      });
      setNewChapTitle("");
      setNewChapContent("");
      setCreatingChapter(false);
      await loadChapters(created.id);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  if (chapters.length === 0) {
    return (
      <Card>
        <CardContent className="flex flex-col items-center justify-center py-16 text-center">
          <p className="text-sm font-medium">当前项目尚未导入小说章节</p>
          <p className="mt-1 text-xs text-muted-foreground">
            请先前往“小说导入”解析并确认 TXT / EPUB / DOCX 章节目录
          </p>
          <Button className="mt-4" size="sm" onClick={() => setActivePage("import")}>
            前往小说导入
          </Button>
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-4">
      {/* Top Search Bar */}
      <form onSubmit={handleSearch} className="flex flex-wrap items-center gap-2">
        <div className="relative flex-1 min-w-[260px]">
          <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-muted-foreground" />
          <Input
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="全文检索原著（支持 3 字以上 FTS5 Trigram 及 1～2 字短词中文人名回退）..."
            className="pl-9"
          />
        </div>
        <Button type="submit" size="sm" disabled={searching}>
          {searching ? "检索中..." : "全文搜索"}
        </Button>
        {searchHits && (
          <Button type="button" size="sm" variant="outline" onClick={() => setSearchHits(null)}>
            清除结果
          </Button>
        )}
        <Button
          type="button"
          size="sm"
          variant="secondary"
          onClick={() => setCreatingChapter((v) => !v)}
        >
          <Plus className="h-3.5 w-3.5" />
          新建章节
        </Button>
      </form>

      {localError && (
        <div className="rounded-md border border-destructive/40 bg-destructive/15 px-3 py-2 text-xs text-red-200">
          {localError}
        </div>
      )}

      {creatingChapter && (
        <Card>
          <CardContent className="p-4">
            <form onSubmit={handleCreateManualChapter} className="space-y-3">
              <div className="text-xs font-medium">手动新增章节</div>
              <Input
                value={newChapTitle}
                onChange={(e) => setNewChapTitle(e.target.value)}
                placeholder="章节标题"
              />
              <Textarea
                value={newChapContent}
                onChange={(e) => setNewChapContent(e.target.value)}
                placeholder="输入章节正文..."
                rows={4}
              />
              <div className="flex justify-end gap-2">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => setCreatingChapter(false)}
                >
                  取消
                </Button>
                <Button type="submit" size="sm">
                  保存新章节
                </Button>
              </div>
            </form>
          </CardContent>
        </Card>
      )}

      {searchHits && (
        <Card className="border-primary/40">
          <CardContent className="p-4 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium">
                搜索结果：共 {searchHits.length} 条命中
                {searchHits[0] && (
                  <Badge variant="outline" className="ml-2">
                    {searchHits[0].searchMode === "fts5_trigram"
                      ? "FTS5 Trigram"
                      : "短词 LIKE 回退"}
                  </Badge>
                )}
              </span>
            </div>
            {searchHits.length === 0 ? (
              <p className="text-xs text-muted-foreground">未找到匹配的原文段落。</p>
            ) : (
              <div className="max-h-48 overflow-y-auto divide-y divide-border rounded border border-border">
                {searchHits.map((hit) => (
                  <button
                    key={hit.segmentId}
                    type="button"
                    onClick={() => jumpToHit(hit)}
                    className="w-full p-2.5 text-left text-xs hover:bg-accent/50 transition-colors"
                  >
                    <div className="flex items-center justify-between text-[11px] text-muted-foreground">
                      <span>
                        第 {hit.chapterNumber} 章 · {hit.chapterTitle}
                      </span>
                      <span>段落 #{hit.segmentIndex + 1}</span>
                    </div>
                    <p className="mt-1 line-clamp-2 text-foreground">{hit.content}</p>
                  </button>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      )}

      {/* Split Pane: Left Chapter TOC + Right Paginated Segment Reader */}
      <div className="grid gap-4 lg:grid-cols-12">
        <Card className="lg:col-span-4">
          <CardContent className="p-3">
            <div className="mb-2 flex items-center justify-between text-xs text-muted-foreground px-1">
              <span>章节目录（共 {chapters.length} 章）</span>
            </div>
            <div className="max-h-[600px] overflow-y-auto space-y-1">
              {chapters.map((chap, idx) => {
                const selected = chap.id === selectedChapterId;
                return (
                  <div
                    key={chap.id}
                    className={`rounded-md border p-2 text-xs transition-colors ${
                      selected
                        ? "border-primary/60 bg-primary/10"
                        : "border-transparent hover:bg-accent/40"
                    } ${chap.isIgnored ? "opacity-55" : ""}`}
                  >
                    {renamingId === chap.id ? (
                      <div className="flex items-center gap-1">
                        <Input
                          value={renameText}
                          onChange={(e) => setRenameText(e.target.value)}
                          className="h-7 text-xs"
                          autoFocus
                        />
                        <Button size="sm" onClick={() => void handleRenameSubmit(chap.id)}>
                          保存
                        </Button>
                      </div>
                    ) : (
                      <div className="flex items-start justify-between gap-2">
                        <button
                          type="button"
                          onClick={() => {
                            setSelectedChapterId(chap.id);
                            setSegOffset(0);
                            setHighlightSegmentId(null);
                          }}
                          className="min-w-0 flex-1 text-left"
                        >
                          <div className="truncate font-medium">
                            {chap.chapterNumber}. {chap.title}
                          </div>
                          <div className="mt-0.5 text-[11px] text-muted-foreground">
                            {chap.wordCount} 字 · {chap.segmentCount} 段
                            {chap.isIgnored ? " · 已忽略" : ""}
                          </div>
                        </button>
                        <div className="flex items-center gap-0.5 shrink-0">
                          <button
                            type="button"
                            title="重命名"
                            onClick={() => {
                              setRenamingId(chap.id);
                              setRenameText(chap.title);
                            }}
                            className="rounded p-1 hover:bg-accent"
                          >
                            <Pencil className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            title="忽略/恢复"
                            onClick={() => void handleToggleIgnore(chap)}
                            className="rounded p-1 hover:bg-accent"
                          >
                            <EyeOff className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            title="上移"
                            disabled={idx === 0}
                            onClick={() => void handleMove(idx, -1)}
                            className="rounded p-1 hover:bg-accent disabled:opacity-30"
                          >
                            <ArrowUp className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            title="下移"
                            disabled={idx === chapters.length - 1}
                            onClick={() => void handleMove(idx, 1)}
                            className="rounded p-1 hover:bg-accent disabled:opacity-30"
                          >
                            <ArrowDown className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            title="与下一章合并"
                            disabled={idx === chapters.length - 1}
                            onClick={() => void handleMergeWithNext(idx)}
                            className="rounded p-1 hover:bg-accent disabled:opacity-30"
                          >
                            <Merge className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </CardContent>
        </Card>

        <Card className="lg:col-span-8">
          <CardContent className="p-5">
            {!pageData ? (
              <div className="py-16 text-center text-xs text-muted-foreground">
                正在加载章节段落...
              </div>
            ) : (
              <div className="space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3">
                  <div>
                    <h2 className="text-base font-semibold">
                      {pageData.chapter.volumeTitle ? `[${pageData.chapter.volumeTitle}] ` : ""}
                      {pageData.chapter.title}
                    </h2>
                    <p className="mt-0.5 text-[11px] text-muted-foreground font-mono">
                      第 {pageData.chapter.chapterNumber} 章 · {pageData.chapter.wordCount} 字 · 字节偏移 [
                      {pageData.chapter.startOffset}..{pageData.chapter.endOffset}] · 置信度{" "}
                      {Math.round(pageData.chapter.confidence * 100)}%
                    </p>
                  </div>
                  <div className="flex items-center gap-2 text-xs">
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={segOffset === 0}
                      onClick={() => setSegOffset((o) => Math.max(0, o - pageSize))}
                    >
                      上一页
                    </Button>
                    <span className="text-muted-foreground">
                      {segOffset + 1}–{Math.min(segOffset + pageSize, pageData.totalSegments)} /{" "}
                      {pageData.totalSegments} 段
                    </span>
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={segOffset + pageSize >= pageData.totalSegments}
                      onClick={() => setSegOffset((o) => o + pageSize)}
                    >
                      下一页
                    </Button>
                  </div>
                </div>

                <div className="max-h-[540px] overflow-y-auto space-y-2.5 pr-1">
                  {pageData.segments.map((seg) => {
                    const isHighlighted = seg.id === highlightSegmentId;
                    return (
                      <div
                        key={seg.id}
                        className={`group flex items-start gap-3 rounded-md p-2 text-sm leading-relaxed transition-colors ${
                          isHighlighted
                            ? "border border-primary bg-primary/15"
                            : "hover:bg-accent/30"
                        }`}
                      >
                        <span className="mt-1 w-10 shrink-0 select-none font-mono text-[10px] text-muted-foreground">
                          P{seg.segmentIndex + 1}
                        </span>
                        <p className="flex-1 whitespace-pre-wrap text-foreground/95">
                          {seg.content}
                        </p>
                        {seg.segmentIndex > 0 && (
                          <button
                            type="button"
                            title="从此段落拆分为新章节"
                            onClick={() => void handleSplitAtSegment(seg.segmentIndex)}
                            className="opacity-0 group-hover:opacity-100 shrink-0 rounded p-1 text-muted-foreground hover:bg-accent hover:text-foreground transition-opacity"
                          >
                            <Scissors className="h-3.5 w-3.5" />
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
