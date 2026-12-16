import { useEffect, useState } from "react";
import {
  BookMarked,
  Check,
  Clock,
  ExternalLink,
  Globe,
  Network,
  Plus,
  Sparkles,
  Users,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input, Textarea } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import {
  APPROVAL_LABELS,
  type ApprovalStatus,
  type CharacterDto,
  type EvidenceItemDto,
  type FactionDto,
  type ForeshadowingDto,
  type RelationshipDto,
  type TimelineEventDto,
  type WorldRuleDto,
} from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

type BibleTab = "characters" | "relationships" | "world" | "timeline" | "foreshadowing";

export function StoryBiblePage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const setActivePage = useAppStore((s) => s.setActivePage);
  const jumpToReaderEvidence = useAppStore((s) => s.jumpToReaderEvidence);

  const [tab, setTab] = useState<BibleTab>("characters");
  const [characters, setCharacters] = useState<CharacterDto[]>([]);
  const [relationships, setRelationships] = useState<RelationshipDto[]>([]);
  const [worldRules, setWorldRules] = useState<WorldRuleDto[]>([]);
  const [factions, setFactions] = useState<FactionDto[]>([]);
  const [timeline, setTimeline] = useState<TimelineEventDto[]>([]);
  const [foreshadowing, setForeshadowing] = useState<ForeshadowingDto[]>([]);

  const [evidencePanel, setEvidencePanel] = useState<{
    title: string;
    items: EvidenceItemDto[];
  } | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Quick manual add states
  const [newCharName, setNewCharName] = useState("");
  const [newCharIdentity, setNewCharIdentity] = useState("");
  const [newRuleTitle, setNewRuleTitle] = useState("");
  const [newRuleDesc, setNewRuleDesc] = useState("");
  const [newEventTitle, setNewEventTitle] = useState("");
  const [newEventTime, setNewEventTime] = useState("");
  const [newFsTitle, setNewFsTitle] = useState("");
  const [newFsDesc, setNewFsDesc] = useState("");

  async function loadAll() {
    if (!activeProject) return;
    setError(null);
    try {
      const [c, r, w, f, t, fs] = await Promise.all([
        ipc.bibleCharactersList(activeProject.id),
        ipc.bibleRelationshipsList(activeProject.id),
        ipc.bibleWorldRulesList(activeProject.id),
        ipc.bibleFactionsList(activeProject.id),
        ipc.bibleTimelineList(activeProject.id),
        ipc.bibleForeshadowingList(activeProject.id),
      ]);
      setCharacters(c);
      setRelationships(r);
      setWorldRules(w);
      setFactions(f);
      setTimeline(t);
      setForeshadowing(fs);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  useEffect(() => {
    void loadAll();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject?.id]);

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

  async function setApproval(entityType: string, entityId: string, status: ApprovalStatus) {
    if (!activeProject) return;
    try {
      await ipc.bibleEntitySetApproval(activeProject.id, entityType, entityId, status);
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function openEvidence(targetType: string, targetId: string, title: string) {
    if (!activeProject) return;
    try {
      const items = await ipc.bibleEvidenceList(activeProject.id, targetType, targetId);
      setEvidencePanel({ title, items });
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleAddChar(e: React.FormEvent) {
    e.preventDefault();
    if (!activeProject || !newCharName.trim()) return;
    setError(null);
    try {
      await ipc.bibleCharacterUpsert({
        projectId: activeProject.id,
        name: newCharName.trim(),
        identity: newCharIdentity.trim() || null,
        approvalStatus: "approved",
      });
      setNewCharName("");
      setNewCharIdentity("");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleAddWorldRule(e: React.FormEvent) {
    e.preventDefault();
    if (!activeProject || !newRuleTitle.trim()) return;
    setError(null);
    try {
      await ipc.bibleWorldRuleUpsert({
        projectId: activeProject.id,
        category: "世界规则",
        title: newRuleTitle.trim(),
        description: newRuleDesc.trim(),
        approvalStatus: "approved",
      });
      setNewRuleTitle("");
      setNewRuleDesc("");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleAddTimeline(e: React.FormEvent) {
    e.preventDefault();
    if (!activeProject || !newEventTitle.trim()) return;
    setError(null);
    try {
      await ipc.bibleTimelineUpsert({
        projectId: activeProject.id,
        title: newEventTitle.trim(),
        storyTime: newEventTime.trim() || null,
        narrativeOrder: (timeline.length + 1) * 10,
        isTimeUncertain: !newEventTime.trim(),
        approvalStatus: "approved",
      });
      setNewEventTitle("");
      setNewEventTime("");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleAddForeshadowing(e: React.FormEvent) {
    e.preventDefault();
    if (!activeProject || !newFsTitle.trim()) return;
    setError(null);
    try {
      await ipc.bibleForeshadowingUpsert({
        projectId: activeProject.id,
        title: newFsTitle.trim(),
        description: newFsDesc.trim(),
        status: "open",
        approvalStatus: "approved",
      });
      setNewFsTitle("");
      setNewFsDesc("");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-xl font-semibold tracking-tight">小说圣经（Story Bible）</h1>
        <p className="mt-1 text-xs text-muted-foreground">
          人工审核确认后的设定在后续改编与剧本生成中享有最高优先级，且不会被 AI 重新分析自动覆盖
        </p>
      </div>

      {error && (
        <div className="rounded-md border border-destructive/40 bg-destructive/15 px-4 py-2.5 text-xs text-red-200">
          {error}
        </div>
      )}

      {/* Tabs */}
      <div className="flex flex-wrap gap-1.5 border-b border-border pb-2">
        {(
          [
            { id: "characters", label: `人物档案 (${characters.length})`, icon: Users },
            { id: "relationships", label: `人物关系图 (${relationships.length})`, icon: Network },
            {
              id: "world",
              label: `世界观与势力 (${worldRules.length + factions.length})`,
              icon: Globe,
            },
            { id: "timeline", label: `时间线 (${timeline.length})`, icon: Clock },
            { id: "foreshadowing", label: `伏笔管理 (${foreshadowing.length})`, icon: Sparkles },
          ] as Array<{ id: BibleTab; label: string; icon: typeof Users }>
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

      {/* Characters Tab */}
      {tab === "characters" && (
        <div className="space-y-4">
          <form onSubmit={handleAddChar} className="flex flex-wrap gap-2">
            <Input
              value={newCharName}
              onChange={(e) => setNewCharName(e.target.value)}
              placeholder="新增人物姓名..."
              className="w-48"
            />
            <Input
              value={newCharIdentity}
              onChange={(e) => setNewCharIdentity(e.target.value)}
              placeholder="身份/定位..."
              className="w-64"
            />
            <Button type="submit" size="sm">
              <Plus className="h-3.5 w-3.5" />
              手动录入已确认人物
            </Button>
          </form>

          {characters.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {characters.map((c) => (
                <Card key={c.id}>
                  <CardContent className="p-4 space-y-2 text-xs">
                    <div className="flex items-start justify-between gap-2">
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-sm font-semibold">{c.name}</span>
                          <ApprovalBadge status={c.approvalStatus} />
                        </div>
                        {c.aliases.length > 0 && (
                          <div className="mt-0.5 text-[11px] text-muted-foreground">
                            别名：{c.aliases.join("、")}
                          </div>
                        )}
                      </div>
                      <ApprovalActions
                        onApprove={() => void setApproval("character", c.id, "approved")}
                        onReject={() => void setApproval("character", c.id, "rejected")}
                        onEvidence={() => void openEvidence("character", c.id, `人物：${c.name}`)}
                      />
                    </div>
                    <p className="text-muted-foreground">
                      {[c.identity, c.personality, c.appearance, c.motivation, c.description]
                        .filter(Boolean)
                        .join(" · ") || "暂无详细描述"}
                    </p>
                  </CardContent>
                </Card>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Relationships Tab + Interactive SVG Graph */}
      {tab === "relationships" && (
        <div className="space-y-4">
          {characters.length > 0 && relationships.length > 0 && (
            <Card>
              <CardHeader className="pb-2">
                <CardTitle className="text-sm">人物关系图谱（支持随章节演化的关系边）</CardTitle>
              </CardHeader>
              <CardContent>
                <RelationshipSvgGraph characters={characters} relationships={relationships} />
              </CardContent>
            </Card>
          )}

          {relationships.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : (
            <div className="space-y-2">
              {relationships.map((r) => (
                <Card key={r.id}>
                  <CardContent className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
                    <div>
                      <div className="flex items-center gap-2 font-medium">
                        <span>{r.sourceCharacterName}</span>
                        <Badge variant="default">{r.relationshipType}</Badge>
                        <span>{r.targetCharacterName}</span>
                        <ApprovalBadge status={r.approvalStatus} />
                        {r.validFromChapter && (
                          <Badge variant="outline">
                            第 {r.validFromChapter} 章起
                            {r.validToChapter ? ` 至第 ${r.validToChapter} 章` : ""}
                          </Badge>
                        )}
                      </div>
                      <p className="mt-1 text-muted-foreground">{r.description}</p>
                    </div>
                    <ApprovalActions
                      onApprove={() => void setApproval("relationship", r.id, "approved")}
                      onReject={() => void setApproval("relationship", r.id, "rejected")}
                      onEvidence={() =>
                        void openEvidence(
                          "relationship",
                          r.id,
                          `关系：${r.sourceCharacterName} → ${r.targetCharacterName}`
                        )
                      }
                    />
                  </CardContent>
                </Card>
              ))}
            </div>
          )}
        </div>
      )}

      {/* World Rules & Factions Tab */}
      {tab === "world" && (
        <div className="space-y-4">
          <form onSubmit={handleAddWorldRule} className="flex flex-wrap gap-2">
            <Input
              value={newRuleTitle}
              onChange={(e) => setNewRuleTitle(e.target.value)}
              placeholder="新增世界规则标题..."
              className="w-56"
            />
            <Input
              value={newRuleDesc}
              onChange={(e) => setNewRuleDesc(e.target.value)}
              placeholder="规则说明与限制..."
              className="flex-1 min-w-[220px]"
            />
            <Button type="submit" size="sm">
              <Plus className="h-3.5 w-3.5" />
              录入规则
            </Button>
          </form>

          <div className="grid gap-4 lg:grid-cols-2">
            <Card>
              <CardHeader>
                <CardTitle className="text-sm">世界观规则（{worldRules.length}）</CardTitle>
              </CardHeader>
              <CardContent className="space-y-2.5 text-xs">
                {worldRules.length === 0 ? (
                  <p className="text-muted-foreground">暂无世界规则。</p>
                ) : (
                  worldRules.map((w) => (
                    <div key={w.id} className="rounded border border-border p-3 space-y-1">
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-1.5 font-medium">
                          <Badge variant="outline">{w.category}</Badge>
                          <span>{w.title}</span>
                          <ApprovalBadge status={w.approvalStatus} />
                        </div>
                        <ApprovalActions
                          onApprove={() => void setApproval("world_rule", w.id, "approved")}
                          onReject={() => void setApproval("world_rule", w.id, "rejected")}
                          onEvidence={() =>
                            void openEvidence("world_rule", w.id, `世界规则：${w.title}`)
                          }
                        />
                      </div>
                      <p className="text-muted-foreground">{w.description}</p>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle className="text-sm">势力组织（{factions.length}）</CardTitle>
              </CardHeader>
              <CardContent className="space-y-2.5 text-xs">
                {factions.length === 0 ? (
                  <p className="text-muted-foreground">暂无势力组织。</p>
                ) : (
                  factions.map((f) => (
                    <div key={f.id} className="rounded border border-border p-3 space-y-1">
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2 font-medium">
                          <span>{f.name}</span>
                          <ApprovalBadge status={f.approvalStatus} />
                        </div>
                        <ApprovalActions
                          onApprove={() => void setApproval("faction", f.id, "approved")}
                          onReject={() => void setApproval("faction", f.id, "rejected")}
                        />
                      </div>
                      <p className="text-muted-foreground">{f.description}</p>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>
          </div>
        </div>
      )}

      {/* Timeline Tab */}
      {tab === "timeline" && (
        <div className="space-y-4">
          <form onSubmit={handleAddTimeline} className="flex flex-wrap gap-2">
            <Input
              value={newEventTitle}
              onChange={(e) => setNewEventTitle(e.target.value)}
              placeholder="新增时间线事件名称..."
              className="w-60"
            />
            <Input
              value={newEventTime}
              onChange={(e) => setNewEventTime(e.target.value)}
              placeholder="故事内发生时间（留空记为不确定）..."
              className="w-64"
            />
            <Button type="submit" size="sm">
              <Plus className="h-3.5 w-3.5" />
              录入事件
            </Button>
          </form>

          {timeline.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : (
            <div className="space-y-2">
              {timeline.map((ev) => (
                <Card key={ev.id}>
                  <CardContent className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
                    <div>
                      <div className="flex items-center gap-2 font-medium">
                        <Badge variant="outline">叙述序 #{ev.narrativeOrder}</Badge>
                        <span>{ev.title}</span>
                        <Badge variant={ev.isTimeUncertain ? "warning" : "secondary"}>
                          故事时间：{ev.storyTime || "不确定"}
                        </Badge>
                        <ApprovalBadge status={ev.approvalStatus} />
                      </div>
                      <p className="mt-1 text-muted-foreground">{ev.description}</p>
                    </div>
                    <ApprovalActions
                      onApprove={() => void setApproval("timeline_event", ev.id, "approved")}
                      onReject={() => void setApproval("timeline_event", ev.id, "rejected")}
                      onEvidence={() =>
                        void openEvidence("timeline_event", ev.id, `事件：${ev.title}`)
                      }
                    />
                  </CardContent>
                </Card>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Foreshadowing Tab */}
      {tab === "foreshadowing" && (
        <div className="space-y-4">
          <form onSubmit={handleAddForeshadowing} className="space-y-2">
            <div className="flex flex-wrap gap-2">
              <Input
                value={newFsTitle}
                onChange={(e) => setNewFsTitle(e.target.value)}
                placeholder="新增伏笔标题..."
                className="w-60"
              />
              <Button type="submit" size="sm">
                <Plus className="h-3.5 w-3.5" />
                录入伏笔
              </Button>
            </div>
            <Textarea
              value={newFsDesc}
              onChange={(e) => setNewFsDesc(e.target.value)}
              placeholder="伏笔内容与预计回收线索..."
              rows={2}
            />
          </form>

          {foreshadowing.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : (
            <div className="space-y-2">
              {foreshadowing.map((fs) => (
                <Card key={fs.id}>
                  <CardContent className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
                    <div>
                      <div className="flex items-center gap-2 font-medium">
                        <span>{fs.title}</span>
                        <Badge variant={fs.status === "resolved" ? "success" : "warning"}>
                          {fs.status}
                        </Badge>
                        <ApprovalBadge status={fs.approvalStatus} />
                      </div>
                      <p className="mt-1 text-muted-foreground">{fs.description}</p>
                    </div>
                    <ApprovalActions
                      onApprove={() => void setApproval("foreshadowing", fs.id, "approved")}
                      onReject={() => void setApproval("foreshadowing", fs.id, "rejected")}
                      onEvidence={() =>
                        void openEvidence("foreshadowing", fs.id, `伏笔：${fs.title}`)
                      }
                    />
                  </CardContent>
                </Card>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Evidence Drawer Modal */}
      {evidencePanel && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
          <div className="w-full max-w-2xl rounded-lg border border-border bg-card shadow-2xl">
            <div className="flex items-center justify-between border-b border-border px-5 py-3.5">
              <div className="flex items-center gap-2 text-sm font-semibold">
                <BookMarked className="h-4 w-4 text-primary" />
                原著证据追溯 · {evidencePanel.title}
              </div>
              <Button variant="ghost" size="icon" onClick={() => setEvidencePanel(null)}>
                <X className="h-4 w-4" />
              </Button>
            </div>
            <div className="max-h-[65vh] overflow-y-auto p-5 space-y-3 text-xs">
              {evidencePanel.items.length === 0 ? (
                <p className="py-8 text-center text-muted-foreground">该条目暂无关联原文证据。</p>
              ) : (
                evidencePanel.items.map((ev) => (
                  <div key={ev.id} className="rounded border border-border p-3 space-y-2">
                    <div className="flex items-center justify-between">
                      <span className="font-medium">
                        第 {ev.chapterNumber} 章 · {ev.chapterTitle}（段落 #{ev.segmentIndex + 1}）
                      </span>
                      <div className="flex items-center gap-2">
                        <Badge variant={ev.isVerified ? "success" : "warning"}>
                          {ev.isVerified ? "原文已核实" : "未完全匹配原文"}
                        </Badge>
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => {
                            setEvidencePanel(null);
                            jumpToReaderEvidence({
                              chapterId: ev.chapterId,
                              segmentId: ev.segmentId,
                              segmentIndex: ev.segmentIndex,
                            });
                          }}
                        >
                          <ExternalLink className="h-3 w-3" />
                          跳转原著段落
                        </Button>
                      </div>
                    </div>
                    <blockquote className="border-l-2 border-primary/60 pl-3 text-muted-foreground">
                      “{ev.quote}”
                    </blockquote>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function ApprovalBadge({ status }: { status: ApprovalStatus }) {
  const variant =
    status === "approved"
      ? "success"
      : status === "rejected" || status === "conflict"
        ? "destructive"
        : status === "modified"
          ? "default"
          : "secondary";
  return <Badge variant={variant}>{APPROVAL_LABELS[status]}</Badge>;
}

function ApprovalActions({
  onApprove,
  onReject,
  onEvidence,
}: {
  onApprove: () => void;
  onReject: () => void;
  onEvidence?: () => void;
}) {
  return (
    <div className="flex items-center gap-1 shrink-0">
      {onEvidence && (
        <Button size="sm" variant="outline" onClick={onEvidence} title="查看并跳转原著证据">
          <BookMarked className="h-3 w-3" />
          证据
        </Button>
      )}
      <Button size="sm" variant="outline" onClick={onApprove} title="确认设定（防止被 AI 覆盖）">
        <Check className="h-3 w-3 text-emerald-400" />
      </Button>
      <Button size="sm" variant="outline" onClick={onReject} title="驳回设定">
        <X className="h-3 w-3 text-red-400" />
      </Button>
    </div>
  );
}

function EmptyBibleState({ onGoAnalyze }: { onGoAnalyze: () => void }) {
  return (
    <Card>
      <CardContent className="flex flex-col items-center justify-center py-12 text-center">
        <p className="text-sm font-medium">暂无提取数据</p>
        <p className="mt-1 text-xs text-muted-foreground">
          可前往“小说分析”自动提取，或在上方手动录入已确认设定
        </p>
        <Button className="mt-4" size="sm" onClick={onGoAnalyze}>
          前往 AI 小说分析
        </Button>
      </CardContent>
    </Card>
  );
}

function RelationshipSvgGraph({
  characters,
  relationships,
}: {
  characters: CharacterDto[];
  relationships: RelationshipDto[];
}) {
  const nodes = characters.slice(0, 12);
  const cx = 320;
  const cy = 140;
  const r = 105;
  const coords = new Map<string, { x: number; y: number; name: string }>();
  nodes.forEach((n, idx) => {
    const angle = (2 * Math.PI * idx) / Math.max(nodes.length, 1) - Math.PI / 2;
    coords.set(n.id, {
      x: cx + r * Math.cos(angle),
      y: cy + r * Math.sin(angle),
      name: n.name,
    });
  });

  return (
    <svg viewBox="0 0 640 280" className="w-full h-64 rounded bg-background/60 border border-border">
      {relationships.map((rel) => {
        const a = coords.get(rel.sourceCharacterId);
        const b = coords.get(rel.targetCharacterId);
        if (!a || !b) return null;
        const mx = (a.x + b.x) / 2;
        const my = (a.y + b.y) / 2;
        return (
          <g key={rel.id}>
            <line
              x1={a.x}
              y1={a.y}
              x2={b.x}
              y2={b.y}
              stroke="rgba(129, 140, 248, 0.55)"
              strokeWidth={1.5}
            />
            <text
              x={mx}
              y={my - 4}
              textAnchor="middle"
              fill="#cbd5e1"
              fontSize="10"
            >
              {rel.relationshipType}
            </text>
          </g>
        );
      })}
      {Array.from(coords.entries()).map(([id, pos]) => (
        <g key={id}>
          <circle cx={pos.x} cy={pos.y} r={22} fill="#1e293b" stroke="#6366f1" strokeWidth={1.8} />
          <text
            x={pos.x}
            y={pos.y + 4}
            textAnchor="middle"
            fill="#f8fafc"
            fontSize="11"
            fontWeight="600"
          >
            {pos.name.slice(0, 4)}
          </text>
        </g>
      ))}
    </svg>
  );
}
