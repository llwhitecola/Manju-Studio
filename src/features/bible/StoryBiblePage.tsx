import { useEffect, useMemo, useState } from "react";
import {
  BookMarked,
  Check,
  CheckCheck,
  Clock,
  ExternalLink,
  Filter,
  Globe,
  Network,
  Palette,
  Pencil,
  Plus,
  Save,
  Search,
  Sparkles,
  Trash2,
  Users,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input, Textarea } from "@/components/ui/input";
import {
  TIER_META,
  buildCharacterRelationDegree,
  classifyCharacterTier,
  classifyFactionTier,
  classifyForeshadowingTier,
  classifyTimelineTier,
  classifyWorldRuleTier,
  tierSortRank,
  type ImportanceTier,
} from "@/features/bible/importance";
import { RelationshipSvgGraph } from "@/features/bible/RelationshipSvgGraph";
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

const WORLD_CATEGORIES = [
  "世界规则",
  "修炼/能力体系",
  "地理与地点",
  "历史与制度",
  "重要道具",
  "特殊限制",
];

const RELATIONSHIP_TYPE_PRESETS = ["师徒", "亲属", "盟友", "敌对", "上下级", "合作", "情感", "宿敌"];

const FORESHADOWING_STATUS_OPTIONS: Array<{
  value: string;
  label: string;
  variant: "default" | "secondary" | "destructive" | "outline" | "success" | "warning";
}> = [
  { value: "open", label: "未回收", variant: "warning" },
  { value: "partial", label: "部分回收", variant: "default" },
  { value: "resolved", label: "已回收", variant: "success" },
  { value: "uncertain", label: "暂不确定", variant: "secondary" },
  { value: "not_foreshadowing", label: "确认非伏笔", variant: "outline" },
];

function getForeshadowingMeta(status: string) {
  return (
    FORESHADOWING_STATUS_OPTIONS.find((o) => o.value === status) ?? {
      value: status,
      label: status,
      variant: "secondary" as const,
    }
  );
}

interface CharacterDraft {
  id: string | null;
  name: string;
  aliasesText: string;
  gender: string;
  age: string;
  identity: string;
  description: string;
  personality: string;
  appearance: string;
  background: string;
  abilities: string;
  motivation: string;
  goal: string;
  growthArc: string;
  currentStatus: string;
}

interface RelationshipDraft {
  id: string | null;
  sourceCharacterId: string;
  targetCharacterId: string;
  relationshipType: string;
  description: string;
  validFromChapter: string;
  validToChapter: string;
}

interface WorldRuleDraft {
  id: string | null;
  category: string;
  title: string;
  description: string;
  scope: string;
  limitations: string;
}

interface FactionDraft {
  id: string | null;
  name: string;
  description: string;
}

interface TimelineDraft {
  id: string | null;
  title: string;
  description: string;
  storyTime: string;
  narrativeOrder: number;
  isTimeUncertain: boolean;
}

interface ForeshadowingDraft {
  id: string | null;
  title: string;
  description: string;
  status: string;
  firstChapterId: string | null;
  payoffChapterId: string | null;
}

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

  // Global search, approval & importance tier filter
  const [searchQuery, setSearchQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<"active" | ApprovalStatus>("active");
  const [tierFilter, setTierFilter] = useState<"all" | "important" | "minor">("all");

  // Relationship graph interactive state
  const [graphSelectedCharId, setGraphSelectedCharId] = useState<string | null>(null);
  const [chapterSlice, setChapterSlice] = useState<string>("");

  // Structured editors
  const [charDraft, setCharDraft] = useState<CharacterDraft | null>(null);
  const [relDraft, setRelDraft] = useState<RelationshipDraft | null>(null);
  const [ruleDraft, setRuleDraft] = useState<WorldRuleDraft | null>(null);
  const [factionDraft, setFactionDraft] = useState<FactionDraft | null>(null);
  const [timelineDraft, setTimelineDraft] = useState<TimelineDraft | null>(null);
  const [fsDraft, setFsDraft] = useState<ForeshadowingDraft | null>(null);

  const [evidencePanel, setEvidencePanel] = useState<{
    title: string;
    items: EvidenceItemDto[];
  } | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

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

  // Global summary metrics
  const stats = useMemo(() => {
    const allStatuses: ApprovalStatus[] = [
      ...characters.map((x) => x.approvalStatus),
      ...relationships.map((x) => x.approvalStatus),
      ...worldRules.map((x) => x.approvalStatus),
      ...factions.map((x) => x.approvalStatus),
      ...timeline.map((x) => x.approvalStatus),
      ...foreshadowing.map((x) => x.approvalStatus),
    ];
    const approved = allStatuses.filter((s) => s === "approved").length;
    const pending = allStatuses.filter((s) => s === "pending").length;
    const conflict = allStatuses.filter((s) => s === "conflict").length;
    const rejected = allStatuses.filter((s) => s === "rejected").length;
    return { total: allStatuses.length, approved, pending, conflict, rejected };
  }, [characters, relationships, worldRules, factions, timeline, foreshadowing]);

  const relationDegreeMap = useMemo(
    () => buildCharacterRelationDegree(relationships),
    [relationships]
  );

  const q = searchQuery.trim().toLowerCase();
  const parsedChapterSlice = useMemo(() => {
    const n = Number(chapterSlice.trim());
    return chapterSlice.trim() !== "" && Number.isFinite(n) && n > 0 ? Math.floor(n) : null;
  }, [chapterSlice]);

  const matchesApproval = (status: ApprovalStatus) =>
    statusFilter === "active" ? status !== "rejected" : status === statusFilter;

  const matchesTier = (tier: ImportanceTier) => {
    if (tierFilter === "all") return true;
    if (tierFilter === "important") return tier !== "minor";
    return tier === "minor";
  };

  const characterTiers = useMemo(() => {
    const map = new Map<string, ImportanceTier>();
    for (const c of characters) {
      map.set(c.id, classifyCharacterTier(c, relationDegreeMap.get(c.id) ?? 0));
    }
    return map;
  }, [characters, relationDegreeMap]);

  const filteredCharacters = useMemo(
    () =>
      characters
        .filter((c) => {
          if (!matchesApproval(c.approvalStatus)) return false;
          const tier = characterTiers.get(c.id) ?? "supporting";
          if (!matchesTier(tier)) return false;
          if (!q) return true;
          return (
            c.name.toLowerCase().includes(q) ||
            c.aliases.some((a) => a.toLowerCase().includes(q)) ||
            (c.identity ?? "").toLowerCase().includes(q) ||
            c.personality.toLowerCase().includes(q) ||
            c.appearance.toLowerCase().includes(q) ||
            c.description.toLowerCase().includes(q)
          );
        })
        .sort((a, b) => {
          const rankDiff =
            tierSortRank(characterTiers.get(a.id) ?? "supporting") -
            tierSortRank(characterTiers.get(b.id) ?? "supporting");
          if (rankDiff !== 0) return rankDiff;
          return (relationDegreeMap.get(b.id) ?? 0) - (relationDegreeMap.get(a.id) ?? 0);
        }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [characters, characterTiers, relationDegreeMap, q, statusFilter, tierFilter]
  );

  const filteredRelationships = useMemo(
    () =>
      relationships.filter((r) => {
        if (!matchesApproval(r.approvalStatus)) return false;
        if (
          graphSelectedCharId &&
          r.sourceCharacterId !== graphSelectedCharId &&
          r.targetCharacterId !== graphSelectedCharId
        ) {
          return false;
        }
        if (parsedChapterSlice !== null) {
          if (r.validFromChapter !== null && r.validFromChapter > parsedChapterSlice) return false;
          if (r.validToChapter !== null && r.validToChapter < parsedChapterSlice) return false;
        }
        if (!q) return true;
        return (
          r.sourceCharacterName.toLowerCase().includes(q) ||
          r.targetCharacterName.toLowerCase().includes(q) ||
          r.relationshipType.toLowerCase().includes(q) ||
          r.description.toLowerCase().includes(q)
        );
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [relationships, q, statusFilter, graphSelectedCharId, parsedChapterSlice]
  );

  const filteredWorldRules = useMemo(
    () =>
      worldRules
        .filter((w) => {
          if (!matchesApproval(w.approvalStatus)) return false;
          if (!matchesTier(classifyWorldRuleTier(w))) return false;
          if (!q) return true;
          return (
            w.title.toLowerCase().includes(q) ||
            w.category.toLowerCase().includes(q) ||
            w.description.toLowerCase().includes(q) ||
            w.limitations.toLowerCase().includes(q)
          );
        })
        .sort(
          (a, b) =>
            tierSortRank(classifyWorldRuleTier(a)) - tierSortRank(classifyWorldRuleTier(b))
        ),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [worldRules, q, statusFilter, tierFilter]
  );

  const filteredFactions = useMemo(
    () =>
      factions
        .filter((f) => {
          if (!matchesApproval(f.approvalStatus)) return false;
          if (!matchesTier(classifyFactionTier(f))) return false;
          if (!q) return true;
          return f.name.toLowerCase().includes(q) || f.description.toLowerCase().includes(q);
        })
        .sort(
          (a, b) => tierSortRank(classifyFactionTier(a)) - tierSortRank(classifyFactionTier(b))
        ),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [factions, q, statusFilter, tierFilter]
  );

  const filteredTimeline = useMemo(
    () =>
      timeline.filter((ev) => {
        if (!matchesApproval(ev.approvalStatus)) return false;
        if (!matchesTier(classifyTimelineTier(ev))) return false;
        if (!q) return true;
        return (
          ev.title.toLowerCase().includes(q) ||
          ev.description.toLowerCase().includes(q) ||
          (ev.storyTime ?? "").toLowerCase().includes(q)
        );
      }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [timeline, q, statusFilter, tierFilter]
  );

  const filteredForeshadowing = useMemo(
    () =>
      foreshadowing
        .filter((fs) => {
          if (!matchesApproval(fs.approvalStatus)) return false;
          if (!matchesTier(classifyForeshadowingTier(fs))) return false;
          if (!q) return true;
          return (
            fs.title.toLowerCase().includes(q) ||
            fs.description.toLowerCase().includes(q) ||
            getForeshadowingMeta(fs.status).label.includes(q)
          );
        })
        .sort(
          (a, b) =>
            tierSortRank(classifyForeshadowingTier(a)) -
            tierSortRank(classifyForeshadowingTier(b))
        ),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [foreshadowing, q, statusFilter, tierFilter]
  );

  const activeTabMinorItems = useMemo(() => {
    const list: Array<{ entityType: string; id: string }> = [];
    if (tab === "characters") {
      characters
        .filter(
          (c) => c.approvalStatus !== "rejected" && characterTiers.get(c.id) === "minor"
        )
        .forEach((c) => list.push({ entityType: "character", id: c.id }));
    } else if (tab === "world") {
      worldRules
        .filter(
          (w) => w.approvalStatus !== "rejected" && classifyWorldRuleTier(w) === "minor"
        )
        .forEach((w) => list.push({ entityType: "world_rule", id: w.id }));
      factions
        .filter(
          (f) => f.approvalStatus !== "rejected" && classifyFactionTier(f) === "minor"
        )
        .forEach((f) => list.push({ entityType: "faction", id: f.id }));
    } else if (tab === "timeline") {
      timeline
        .filter(
          (ev) => ev.approvalStatus !== "rejected" && classifyTimelineTier(ev) === "minor"
        )
        .forEach((ev) => list.push({ entityType: "timeline_event", id: ev.id }));
    } else if (tab === "foreshadowing") {
      foreshadowing
        .filter(
          (fs) => fs.approvalStatus !== "rejected" && classifyForeshadowingTier(fs) === "minor"
        )
        .forEach((fs) => list.push({ entityType: "foreshadowing", id: fs.id }));
    }
    return list;
  }, [tab, characters, characterTiers, worldRules, factions, timeline, foreshadowing]);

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
    setError(null);
    try {
      await ipc.bibleEntitySetApproval(activeProject.id, entityType, entityId, status);
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleBulkApproveCurrentTab() {
    if (!activeProject) return;
    const targets: Array<{ entityType: string; id: string }> = [];
    if (tab === "characters") {
      filteredCharacters
        .filter((c) => c.approvalStatus === "pending")
        .forEach((c) => targets.push({ entityType: "character", id: c.id }));
    } else if (tab === "relationships") {
      filteredRelationships
        .filter((r) => r.approvalStatus === "pending")
        .forEach((r) => targets.push({ entityType: "relationship", id: r.id }));
    } else if (tab === "world") {
      filteredWorldRules
        .filter((w) => w.approvalStatus === "pending")
        .forEach((w) => targets.push({ entityType: "world_rule", id: w.id }));
      filteredFactions
        .filter((f) => f.approvalStatus === "pending")
        .forEach((f) => targets.push({ entityType: "faction", id: f.id }));
    } else if (tab === "timeline") {
      filteredTimeline
        .filter((ev) => ev.approvalStatus === "pending")
        .forEach((ev) => targets.push({ entityType: "timeline_event", id: ev.id }));
    } else if (tab === "foreshadowing") {
      filteredForeshadowing
        .filter((fs) => fs.approvalStatus === "pending")
        .forEach((fs) => targets.push({ entityType: "foreshadowing", id: fs.id }));
    }

    if (targets.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      for (const item of targets) {
        await ipc.bibleEntitySetApproval(activeProject.id, item.entityType, item.id, "approved");
      }
      setNotice(`已批量确认当前标签页中的 ${targets.length} 条待审核设定`);
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteEntity(entityType: string, entityId: string, label: string) {
    if (!activeProject) return;
    setBusy(true);
    setError(null);
    try {
      await ipc.bibleEntityDelete(activeProject.id, entityType, entityId);
      setNotice(`已彻底删除「${label}」`);
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handlePurgeRejected() {
    if (!activeProject || stats.rejected === 0) return;
    setBusy(true);
    setError(null);
    try {
      const removed = await ipc.biblePurgeRejected(activeProject.id, null);
      setNotice(`已彻底清空 ${removed} 条已驳回的无关/冗余条目`);
      if (statusFilter === "rejected") setStatusFilter("active");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleBulkRejectMinor() {
    if (!activeProject || activeTabMinorItems.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      for (const item of activeTabMinorItems) {
        await ipc.bibleEntitySetApproval(activeProject.id, item.entityType, item.id, "rejected");
      }
      setNotice(`已将本页 ${activeTabMinorItems.length} 条疑似龙套/低价值条目批量驳回（已从默认视图隐藏）`);
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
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

  // ---- Character CRUD ----
  function startNewCharacter() {
    setCharDraft({
      id: null,
      name: "",
      aliasesText: "",
      gender: "",
      age: "",
      identity: "",
      description: "",
      personality: "",
      appearance: "",
      background: "",
      abilities: "",
      motivation: "",
      goal: "",
      growthArc: "",
      currentStatus: "",
    });
  }

  function startEditCharacter(c: CharacterDto) {
    setCharDraft({
      id: c.id,
      name: c.name,
      aliasesText: c.aliases.join("、"),
      gender: c.gender ?? "",
      age: c.age ?? "",
      identity: c.identity ?? "",
      description: c.description,
      personality: c.personality,
      appearance: c.appearance,
      background: c.background,
      abilities: c.abilities,
      motivation: c.motivation,
      goal: c.goal,
      growthArc: c.growthArc,
      currentStatus: c.currentStatus,
    });
  }

  async function handleSaveCharacter(approve: boolean) {
    if (!activeProject || !charDraft) return;
    if (!charDraft.name.trim()) {
      setError("人物姓名不能为空");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const aliases = charDraft.aliasesText
        .split(/[,，、;；]/)
        .map((s) => s.trim())
        .filter(Boolean);
      await ipc.bibleCharacterUpsert({
        projectId: activeProject.id,
        id: charDraft.id,
        name: charDraft.name.trim(),
        aliases,
        gender: charDraft.gender.trim() || null,
        age: charDraft.age.trim() || null,
        identity: charDraft.identity.trim() || null,
        description: charDraft.description.trim(),
        personality: charDraft.personality.trim(),
        appearance: charDraft.appearance.trim(),
        background: charDraft.background.trim(),
        abilities: charDraft.abilities.trim(),
        motivation: charDraft.motivation.trim(),
        goal: charDraft.goal.trim(),
        growthArc: charDraft.growthArc.trim(),
        currentStatus: charDraft.currentStatus.trim(),
        approvalStatus: approve ? "approved" : "modified",
      });
      setCharDraft(null);
      setNotice(approve ? "已保存并确认人物档案" : "已保存人物档案修改");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  // ---- Relationship CRUD ----
  function startNewRelationship() {
    setRelDraft({
      id: null,
      sourceCharacterId: characters[0]?.id ?? "",
      targetCharacterId: characters[1]?.id ?? characters[0]?.id ?? "",
      relationshipType: "盟友",
      description: "",
      validFromChapter: "",
      validToChapter: "",
    });
  }

  function startEditRelationship(r: RelationshipDto) {
    setRelDraft({
      id: r.id,
      sourceCharacterId: r.sourceCharacterId,
      targetCharacterId: r.targetCharacterId,
      relationshipType: r.relationshipType,
      description: r.description,
      validFromChapter: r.validFromChapter !== null ? String(r.validFromChapter) : "",
      validToChapter: r.validToChapter !== null ? String(r.validToChapter) : "",
    });
  }

  async function handleSaveRelationship(approve: boolean) {
    if (!activeProject || !relDraft) return;
    if (!relDraft.sourceCharacterId || !relDraft.targetCharacterId) {
      setError("请选择关系的双方人物");
      return;
    }
    if (relDraft.sourceCharacterId === relDraft.targetCharacterId) {
      setError("关系双方不能为同一人物");
      return;
    }
    if (!relDraft.relationshipType.trim()) {
      setError("请填写关系类型");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const fromCh = relDraft.validFromChapter.trim() ? Number(relDraft.validFromChapter) : null;
      const toCh = relDraft.validToChapter.trim() ? Number(relDraft.validToChapter) : null;
      await ipc.bibleRelationshipUpsert({
        projectId: activeProject.id,
        id: relDraft.id,
        sourceCharacterId: relDraft.sourceCharacterId,
        targetCharacterId: relDraft.targetCharacterId,
        relationshipType: relDraft.relationshipType.trim(),
        description: relDraft.description.trim(),
        validFromChapter: fromCh && Number.isFinite(fromCh) ? Math.floor(fromCh) : null,
        validToChapter: toCh && Number.isFinite(toCh) ? Math.floor(toCh) : null,
        approvalStatus: approve ? "approved" : "modified",
      });
      setRelDraft(null);
      setNotice(approve ? "已保存并确认人物关系" : "已保存人物关系修改");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  // ---- World Rule & Faction CRUD ----
  function startNewWorldRule() {
    setRuleDraft({
      id: null,
      category: "世界规则",
      title: "",
      description: "",
      scope: "",
      limitations: "",
    });
  }

  function startEditWorldRule(w: WorldRuleDto) {
    setRuleDraft({
      id: w.id,
      category: w.category,
      title: w.title,
      description: w.description,
      scope: w.scope,
      limitations: w.limitations,
    });
  }

  async function handleSaveWorldRule(approve: boolean) {
    if (!activeProject || !ruleDraft) return;
    if (!ruleDraft.title.trim()) {
      setError("世界观规则标题不能为空");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await ipc.bibleWorldRuleUpsert({
        projectId: activeProject.id,
        id: ruleDraft.id,
        category: ruleDraft.category.trim() || "世界规则",
        title: ruleDraft.title.trim(),
        description: ruleDraft.description.trim(),
        scope: ruleDraft.scope.trim(),
        limitations: ruleDraft.limitations.trim(),
        approvalStatus: approve ? "approved" : "modified",
      });
      setRuleDraft(null);
      setNotice(approve ? "已保存并确认世界规则" : "已保存世界规则修改");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  function startNewFaction() {
    setFactionDraft({ id: null, name: "", description: "" });
  }

  function startEditFaction(f: FactionDto) {
    setFactionDraft({ id: f.id, name: f.name, description: f.description });
  }

  async function handleSaveFaction(approve: boolean) {
    if (!activeProject || !factionDraft) return;
    if (!factionDraft.name.trim()) {
      setError("势力名称不能为空");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await ipc.bibleFactionUpsert({
        projectId: activeProject.id,
        id: factionDraft.id,
        name: factionDraft.name.trim(),
        description: factionDraft.description.trim(),
        approvalStatus: approve ? "approved" : "modified",
      });
      setFactionDraft(null);
      setNotice(approve ? "已保存并确认势力组织" : "已保存势力组织修改");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  // ---- Timeline CRUD ----
  function startNewTimeline() {
    const nextOrder =
      timeline.reduce((max, ev) => Math.max(max, ev.narrativeOrder), 0) + 10;
    setTimelineDraft({
      id: null,
      title: "",
      description: "",
      storyTime: "",
      narrativeOrder: nextOrder,
      isTimeUncertain: true,
    });
  }

  function startEditTimeline(ev: TimelineEventDto) {
    setTimelineDraft({
      id: ev.id,
      title: ev.title,
      description: ev.description,
      storyTime: ev.storyTime ?? "",
      narrativeOrder: ev.narrativeOrder,
      isTimeUncertain: ev.isTimeUncertain,
    });
  }

  async function handleSaveTimeline(approve: boolean) {
    if (!activeProject || !timelineDraft) return;
    if (!timelineDraft.title.trim()) {
      setError("时间线事件标题不能为空");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await ipc.bibleTimelineUpsert({
        projectId: activeProject.id,
        id: timelineDraft.id,
        title: timelineDraft.title.trim(),
        description: timelineDraft.description.trim(),
        storyTime: timelineDraft.storyTime.trim() || null,
        narrativeOrder: timelineDraft.narrativeOrder || 10,
        isTimeUncertain: timelineDraft.isTimeUncertain || !timelineDraft.storyTime.trim(),
        approvalStatus: approve ? "approved" : "modified",
      });
      setTimelineDraft(null);
      setNotice(approve ? "已保存并确认时间线事件" : "已保存时间线事件");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  // ---- Foreshadowing CRUD ----
  function startNewForeshadowing() {
    setFsDraft({
      id: null,
      title: "",
      description: "",
      status: "open",
      firstChapterId: null,
      payoffChapterId: null,
    });
  }

  function startEditForeshadowing(fs: ForeshadowingDto) {
    setFsDraft({
      id: fs.id,
      title: fs.title,
      description: fs.description,
      status: fs.status,
      firstChapterId: fs.firstChapterId,
      payoffChapterId: fs.payoffChapterId,
    });
  }

  async function handleSaveForeshadowing(approve: boolean) {
    if (!activeProject || !fsDraft) return;
    if (!fsDraft.title.trim()) {
      setError("伏笔标题不能为空");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await ipc.bibleForeshadowingUpsert({
        projectId: activeProject.id,
        id: fsDraft.id,
        title: fsDraft.title.trim(),
        description: fsDraft.description.trim(),
        firstChapterId: fsDraft.firstChapterId,
        payoffChapterId: fsDraft.payoffChapterId,
        status: fsDraft.status,
        approvalStatus: approve ? "approved" : "modified",
      });
      setFsDraft(null);
      setNotice(approve ? "已保存并确认伏笔" : "已保存伏笔修改");
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleQuickForeshadowingStatus(fs: ForeshadowingDto, nextStatus: string) {
    if (!activeProject) return;
    setError(null);
    try {
      await ipc.bibleForeshadowingUpsert({
        projectId: activeProject.id,
        id: fs.id,
        title: fs.title,
        description: fs.description,
        firstChapterId: fs.firstChapterId,
        payoffChapterId: fs.payoffChapterId,
        status: nextStatus,
        approvalStatus: fs.approvalStatus,
      });
      await loadAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  // Count pending items in active tab for bulk approve button
  const activeTabPendingCount = useMemo(() => {
    if (tab === "characters") return filteredCharacters.filter((x) => x.approvalStatus === "pending").length;
    if (tab === "relationships") return filteredRelationships.filter((x) => x.approvalStatus === "pending").length;
    if (tab === "world") {
      return (
        filteredWorldRules.filter((x) => x.approvalStatus === "pending").length +
        filteredFactions.filter((x) => x.approvalStatus === "pending").length
      );
    }
    if (tab === "timeline") return filteredTimeline.filter((x) => x.approvalStatus === "pending").length;
    return filteredForeshadowing.filter((x) => x.approvalStatus === "pending").length;
  }, [tab, filteredCharacters, filteredRelationships, filteredWorldRules, filteredFactions, filteredTimeline, filteredForeshadowing]);

  return (
    <div className="space-y-5">
      {/* Header + Stats */}
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">小说圣经（Story Bible）</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            人工审核确认后的设定在后续改编与剧本生成中享有最高优先级，且不会被 AI 重新分析自动覆盖
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <div className="rounded-md border border-border bg-card px-3 py-1.5">
            <span className="text-muted-foreground">圣经总条目：</span>
            <span className="font-semibold">{stats.total}</span>
          </div>
          <div className="rounded-md border border-emerald-500/30 bg-emerald-500/10 px-3 py-1.5 text-emerald-300">
            已确认 {stats.approved}
          </div>
          <div className="rounded-md border border-border bg-card px-3 py-1.5">
            待审核 {stats.pending}
          </div>
          {stats.conflict > 0 && (
            <div className="rounded-md border border-destructive/40 bg-destructive/15 px-3 py-1.5 text-red-200">
              冲突 {stats.conflict}
            </div>
          )}
          {stats.rejected > 0 && (
            <Button
              size="sm"
              variant="outline"
              disabled={busy}
              onClick={() => void handlePurgeRejected()}
              title="从数据库中彻底删除所有已驳回的无关条目"
            >
              <Trash2 className="h-3.5 w-3.5 text-red-400" />
              清空已驳回（{stats.rejected}）
            </Button>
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

      {/* Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-2">
        <div className="flex flex-wrap gap-1.5">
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

        <Button
          size="sm"
          variant="outline"
          onClick={() => setActivePage("visual-bible")}
          title="前往人物视觉设定库配置外貌造型与本地参考图"
        >
          <Palette className="h-3.5 w-3.5" />
          人物视觉设定 →
        </Button>
      </div>

      {/* Shared Search + Approval Filter + Importance Tier + Bulk Actions */}
      <div className="space-y-2 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative">
              <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-muted-foreground" />
              <Input
                className="h-8 w-60 pl-8 text-xs"
                placeholder="搜索当前标签页名称、别名、描述..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
              />
            </div>
            <div className="flex flex-wrap gap-1">
              {(["active", "pending", "approved", "modified", "conflict", "rejected"] as const).map((s) => (
                <button
                  key={s}
                  type="button"
                  onClick={() => setStatusFilter(s)}
                  className={`rounded border px-2 py-1 text-[11px] transition-colors ${
                    statusFilter === s
                      ? "border-primary bg-primary/15 text-primary"
                      : "border-border text-muted-foreground hover:text-foreground"
                  }`}
                >
                  {s === "active"
                    ? "全部有效（藏驳回）"
                    : s === "rejected"
                      ? `已驳回 (${stats.rejected})`
                      : APPROVAL_LABELS[s]}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {activeTabPendingCount > 0 && (
              <Button
                size="sm"
                variant="secondary"
                disabled={busy}
                onClick={() => void handleBulkApproveCurrentTab()}
              >
                <CheckCheck className="h-3.5 w-3.5" />
                批量确认本页待审核（{activeTabPendingCount}）
              </Button>
            )}
          </div>
        </div>

        {/* Importance Tier Bar */}
        {tab !== "relationships" && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-card/60 px-3 py-2">
            <div className="flex flex-wrap items-center gap-1.5">
              <Filter className="h-3.5 w-3.5 text-muted-foreground" />
              <span className="text-[11px] text-muted-foreground">重要度分层：</span>
              {(
                [
                  { id: "important", label: "精简视图（仅核心与配角）" },
                  { id: "all", label: "全部层级" },
                  {
                    id: "minor",
                    label: `疑似龙套/低价值 (${activeTabMinorItems.length})`,
                  },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setTierFilter(opt.id)}
                  className={`rounded border px-2 py-0.5 text-[11px] transition-colors ${
                    tierFilter === opt.id
                      ? "border-primary bg-primary/15 text-primary"
                      : "border-border text-muted-foreground hover:text-foreground"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
            {activeTabMinorItems.length > 0 && (
              <Button
                size="sm"
                variant="outline"
                disabled={busy}
                onClick={() => void handleBulkRejectMinor()}
                title="将本页所有疑似龙套/低价值条目批量驳回，不再干扰后续改编与剧本生成"
              >
                <X className="h-3 w-3 text-red-400" />
                一键驳回本页龙套/低价值（{activeTabMinorItems.length}）
              </Button>
            )}
          </div>
        )}
      </div>

      {/* Tab 1: Characters */}
      {tab === "characters" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button size="sm" onClick={startNewCharacter}>
              <Plus className="h-3.5 w-3.5" />
              手动录入已确认人物
            </Button>
          </div>

          {charDraft && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {charDraft.id ? `编辑人物档案：${charDraft.name}` : "手动录入人物档案"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setCharDraft(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 md:grid-cols-4">
                  <div className="space-y-1">
                    <label className="font-medium">姓名 *</label>
                    <Input
                      value={charDraft.name}
                      onChange={(e) => setCharDraft({ ...charDraft, name: e.target.value })}
                      placeholder="例如：林渊"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">别名（顿号/逗号分隔）</label>
                    <Input
                      value={charDraft.aliasesText}
                      onChange={(e) => setCharDraft({ ...charDraft, aliasesText: e.target.value })}
                      placeholder="例如：阿渊、林师兄"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">性别</label>
                    <Input
                      value={charDraft.gender}
                      onChange={(e) => setCharDraft({ ...charDraft, gender: e.target.value })}
                      placeholder="男 / 女"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">年龄</label>
                    <Input
                      value={charDraft.age}
                      onChange={(e) => setCharDraft({ ...charDraft, age: e.target.value })}
                      placeholder="例如：18岁"
                    />
                  </div>
                </div>
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1">
                    <label className="font-medium">身份/定位</label>
                    <Input
                      value={charDraft.identity}
                      onChange={(e) => setCharDraft({ ...charDraft, identity: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">性格特征</label>
                    <Input
                      value={charDraft.personality}
                      onChange={(e) => setCharDraft({ ...charDraft, personality: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">当前状态</label>
                    <Input
                      value={charDraft.currentStatus}
                      onChange={(e) => setCharDraft({ ...charDraft, currentStatus: e.target.value })}
                    />
                  </div>
                </div>
                <div className="grid gap-3 md:grid-cols-2">
                  <div className="space-y-1">
                    <label className="font-medium">外貌描写</label>
                    <Textarea
                      rows={2}
                      value={charDraft.appearance}
                      onChange={(e) => setCharDraft({ ...charDraft, appearance: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">能力 / 功法 / 特长</label>
                    <Textarea
                      rows={2}
                      value={charDraft.abilities}
                      onChange={(e) => setCharDraft({ ...charDraft, abilities: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">核心动机与目标</label>
                    <Input
                      value={charDraft.motivation}
                      onChange={(e) => setCharDraft({ ...charDraft, motivation: e.target.value })}
                      placeholder="内在动机..."
                    />
                    <Input
                      className="mt-1.5"
                      value={charDraft.goal}
                      onChange={(e) => setCharDraft({ ...charDraft, goal: e.target.value })}
                      placeholder="阶段/终极目标..."
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">成长轨迹</label>
                    <Textarea
                      rows={2}
                      value={charDraft.growthArc}
                      onChange={(e) => setCharDraft({ ...charDraft, growthArc: e.target.value })}
                    />
                  </div>
                </div>
                <div className="grid gap-3 md:grid-cols-2">
                  <div className="space-y-1">
                    <label className="font-medium">背景经历</label>
                    <Textarea
                      rows={2}
                      value={charDraft.background}
                      onChange={(e) => setCharDraft({ ...charDraft, background: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">综合简介</label>
                    <Textarea
                      rows={2}
                      value={charDraft.description}
                      onChange={(e) => setCharDraft({ ...charDraft, description: e.target.value })}
                    />
                  </div>
                </div>
                <div className="flex justify-end gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={() => void handleSaveCharacter(false)}
                  >
                    <Save className="h-3.5 w-3.5" />
                    保存修改
                  </Button>
                  <Button
                    size="sm"
                    disabled={busy}
                    onClick={() => void handleSaveCharacter(true)}
                  >
                    <Check className="h-3.5 w-3.5" />
                    保存并确认
                  </Button>
                </div>
              </CardContent>
            </Card>
          )}

          {characters.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : filteredCharacters.length === 0 ? (
            <EmptyFilterState />
          ) : (
            <div className="grid gap-3 md:grid-cols-2">
              {filteredCharacters.map((c) => {
                const tier = characterTiers.get(c.id) ?? "supporting";
                const tierMeta = TIER_META[tier];
                return (
                <Card key={c.id}>
                  <CardContent className="space-y-2.5 p-4 text-xs">
                    <div className="flex items-start justify-between gap-2">
                      <div>
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-sm font-semibold">{c.name}</span>
                          <Badge variant={tierMeta.variant}>{tierMeta.label}</Badge>
                          <ApprovalBadge status={c.approvalStatus} />
                          {c.gender && <Badge variant="outline">{c.gender}</Badge>}
                          {c.age && <Badge variant="outline">{c.age}</Badge>}
                        </div>
                        {c.aliases.length > 0 && (
                          <div className="mt-0.5 text-[11px] text-muted-foreground">
                            别名：{c.aliases.join("、")}
                          </div>
                        )}
                      </div>
                      <ApprovalActions
                        onEdit={() => startEditCharacter(c)}
                        onApprove={() => void setApproval("character", c.id, "approved")}
                        onReject={() => void setApproval("character", c.id, "rejected")}
                        onDelete={() => void handleDeleteEntity("character", c.id, c.name)}
                        onEvidence={() => void openEvidence("character", c.id, `人物：${c.name}`)}
                      />
                    </div>

                    <div className="grid gap-1 text-[11px] text-muted-foreground">
                      {c.identity && (
                        <div>
                          <span className="font-medium text-foreground/80">身份：</span>
                          {c.identity}
                        </div>
                      )}
                      {c.personality && (
                        <div>
                          <span className="font-medium text-foreground/80">性格：</span>
                          {c.personality}
                        </div>
                      )}
                      {c.appearance && (
                        <div>
                          <span className="font-medium text-foreground/80">外貌：</span>
                          {c.appearance}
                        </div>
                      )}
                      {c.abilities && (
                        <div>
                          <span className="font-medium text-foreground/80">能力：</span>
                          {c.abilities}
                        </div>
                      )}
                      {(c.motivation || c.goal) && (
                        <div>
                          <span className="font-medium text-foreground/80">动机/目标：</span>
                          {[c.motivation, c.goal].filter(Boolean).join(" / ")}
                        </div>
                      )}
                      {c.growthArc && (
                        <div>
                          <span className="font-medium text-foreground/80">成长弧光：</span>
                          {c.growthArc}
                        </div>
                      )}
                      {c.currentStatus && (
                        <div>
                          <span className="font-medium text-foreground/80">当前状态：</span>
                          {c.currentStatus}
                        </div>
                      )}
                      {c.description && (
                        <div className="pt-0.5 text-muted-foreground/90">{c.description}</div>
                      )}
                      {!c.identity &&
                        !c.personality &&
                        !c.appearance &&
                        !c.abilities &&
                        !c.description && <div>暂无详细描述，点击右上角编辑补全。</div>}
                    </div>
                  </CardContent>
                </Card>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Tab 2: Relationships + Interactive SVG Graph */}
      {tab === "relationships" && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-muted-foreground">按章节切片查看生效关系：</span>
              <Input
                type="number"
                min={1}
                className="h-8 w-36 text-xs"
                placeholder="留空看全书"
                value={chapterSlice}
                onChange={(e) => setChapterSlice(e.target.value)}
              />
              {graphSelectedCharId && (
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => setGraphSelectedCharId(null)}
                >
                  取消人物高亮
                </Button>
              )}
            </div>
            <Button
              size="sm"
              disabled={characters.length < 2}
              onClick={startNewRelationship}
            >
              <Plus className="h-3.5 w-3.5" />
              手动录入人物关系
            </Button>
          </div>

          {relDraft && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {relDraft.id ? "编辑人物关系" : "新增人物关系"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setRelDraft(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1">
                    <label className="font-medium">源人物</label>
                    <select
                      value={relDraft.sourceCharacterId}
                      onChange={(e) =>
                        setRelDraft({ ...relDraft, sourceCharacterId: e.target.value })
                      }
                      className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                    >
                      {characters.map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.name}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">关系类型</label>
                    <Input
                      value={relDraft.relationshipType}
                      onChange={(e) =>
                        setRelDraft({ ...relDraft, relationshipType: e.target.value })
                      }
                    />
                    <div className="flex flex-wrap gap-1 pt-0.5">
                      {RELATIONSHIP_TYPE_PRESETS.map((t) => (
                        <button
                          key={t}
                          type="button"
                          onClick={() => setRelDraft({ ...relDraft, relationshipType: t })}
                          className="rounded border border-border px-1.5 py-0.5 text-[10px] text-muted-foreground hover:text-foreground"
                        >
                          {t}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">目标人物</label>
                    <select
                      value={relDraft.targetCharacterId}
                      onChange={(e) =>
                        setRelDraft({ ...relDraft, targetCharacterId: e.target.value })
                      }
                      className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                    >
                      {characters.map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.name}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1">
                    <label className="font-medium">生效起始章（可选）</label>
                    <Input
                      type="number"
                      min={1}
                      value={relDraft.validFromChapter}
                      onChange={(e) =>
                        setRelDraft({ ...relDraft, validFromChapter: e.target.value })
                      }
                      placeholder="例如：1"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">生效结束章（可选）</label>
                    <Input
                      type="number"
                      min={1}
                      value={relDraft.validToChapter}
                      onChange={(e) =>
                        setRelDraft({ ...relDraft, validToChapter: e.target.value })
                      }
                      placeholder="留空表示持续生效"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">关系说明</label>
                    <Input
                      value={relDraft.description}
                      onChange={(e) =>
                        setRelDraft({ ...relDraft, description: e.target.value })
                      }
                      placeholder="关系背景或转变原因..."
                    />
                  </div>
                </div>
                <div className="flex justify-end gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={() => void handleSaveRelationship(false)}
                  >
                    <Save className="h-3.5 w-3.5" />
                    保存修改
                  </Button>
                  <Button
                    size="sm"
                    disabled={busy}
                    onClick={() => void handleSaveRelationship(true)}
                  >
                    <Check className="h-3.5 w-3.5" />
                    保存并确认
                  </Button>
                </div>
              </CardContent>
            </Card>
          )}

          {characters.length > 0 && relationships.length > 0 && (
            <Card>
              <CardHeader className="pb-2">
                <CardTitle className="text-sm">
                  交互式人物关系图谱
                  {parsedChapterSlice !== null && (
                    <Badge variant="outline" className="ml-2">
                      第 {parsedChapterSlice} 章切片
                    </Badge>
                  )}
                </CardTitle>
              </CardHeader>
              <CardContent>
                <RelationshipSvgGraph
                  characters={characters}
                  relationships={relationships}
                  selectedCharacterId={graphSelectedCharId}
                  onSelectCharacter={setGraphSelectedCharId}
                  chapterFilter={parsedChapterSlice}
                />
              </CardContent>
            </Card>
          )}

          {relationships.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : filteredRelationships.length === 0 ? (
            <EmptyFilterState />
          ) : (
            <div className="space-y-2">
              {filteredRelationships.map((r) => (
                <Card key={r.id}>
                  <CardContent className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
                    <div>
                      <div className="flex flex-wrap items-center gap-2 font-medium">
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
                      <p className="mt-1 text-muted-foreground">{r.description || "暂无关系说明"}</p>
                    </div>
                    <ApprovalActions
                      onEdit={() => startEditRelationship(r)}
                      onApprove={() => void setApproval("relationship", r.id, "approved")}
                      onReject={() => void setApproval("relationship", r.id, "rejected")}
                      onDelete={() =>
                        void handleDeleteEntity(
                          "relationship",
                          r.id,
                          `${r.sourceCharacterName}→${r.targetCharacterName}`
                        )
                      }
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

      {/* Tab 3: World Rules & Factions */}
      {tab === "world" && (
        <div className="space-y-4">
          <div className="flex flex-wrap justify-end gap-2">
            <Button size="sm" variant="outline" onClick={startNewFaction}>
              <Plus className="h-3.5 w-3.5" />
              录入势力组织
            </Button>
            <Button size="sm" onClick={startNewWorldRule}>
              <Plus className="h-3.5 w-3.5" />
              录入世界观规则
            </Button>
          </div>

          {ruleDraft && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {ruleDraft.id ? `编辑世界规则：${ruleDraft.title}` : "新增世界观规则"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setRuleDraft(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1">
                    <label className="font-medium">分类</label>
                    <select
                      value={ruleDraft.category}
                      onChange={(e) => setRuleDraft({ ...ruleDraft, category: e.target.value })}
                      className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                    >
                      {WORLD_CATEGORIES.map((cat) => (
                        <option key={cat} value={cat}>
                          {cat}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div className="space-y-1 md:col-span-2">
                    <label className="font-medium">规则标题 *</label>
                    <Input
                      value={ruleDraft.title}
                      onChange={(e) => setRuleDraft({ ...ruleDraft, title: e.target.value })}
                      placeholder="例如：灵气枯竭法则 / 筑基境界门槛"
                    />
                  </div>
                </div>
                <div className="space-y-1">
                  <label className="font-medium">详细说明</label>
                  <Textarea
                    rows={2}
                    value={ruleDraft.description}
                    onChange={(e) => setRuleDraft({ ...ruleDraft, description: e.target.value })}
                  />
                </div>
                <div className="grid gap-3 md:grid-cols-2">
                  <div className="space-y-1">
                    <label className="font-medium">适用范围</label>
                    <Input
                      value={ruleDraft.scope}
                      onChange={(e) => setRuleDraft({ ...ruleDraft, scope: e.target.value })}
                      placeholder="例如：青云界全域 / 仅限禁地内"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">代价与限制</label>
                    <Input
                      value={ruleDraft.limitations}
                      onChange={(e) => setRuleDraft({ ...ruleDraft, limitations: e.target.value })}
                      placeholder="例如：违背将遭天劫反噬"
                    />
                  </div>
                </div>
                <div className="flex justify-end gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={() => void handleSaveWorldRule(false)}
                  >
                    <Save className="h-3.5 w-3.5" />
                    保存修改
                  </Button>
                  <Button
                    size="sm"
                    disabled={busy}
                    onClick={() => void handleSaveWorldRule(true)}
                  >
                    <Check className="h-3.5 w-3.5" />
                    保存并确认
                  </Button>
                </div>
              </CardContent>
            </Card>
          )}

          {factionDraft && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {factionDraft.id ? `编辑势力组织：${factionDraft.name}` : "新增势力组织"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setFactionDraft(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="space-y-1">
                  <label className="font-medium">势力名称 *</label>
                  <Input
                    value={factionDraft.name}
                    onChange={(e) => setFactionDraft({ ...factionDraft, name: e.target.value })}
                    placeholder="例如：青云宗 / 暗影教"
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">势力简介与立场</label>
                  <Textarea
                    rows={2}
                    value={factionDraft.description}
                    onChange={(e) =>
                      setFactionDraft({ ...factionDraft, description: e.target.value })
                    }
                  />
                </div>
                <div className="flex justify-end gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={() => void handleSaveFaction(false)}
                  >
                    <Save className="h-3.5 w-3.5" />
                    保存修改
                  </Button>
                  <Button
                    size="sm"
                    disabled={busy}
                    onClick={() => void handleSaveFaction(true)}
                  >
                    <Check className="h-3.5 w-3.5" />
                    保存并确认
                  </Button>
                </div>
              </CardContent>
            </Card>
          )}

          <div className="grid gap-4 lg:grid-cols-2">
            <Card>
              <CardHeader>
                <CardTitle className="text-sm">
                  世界观规则（{filteredWorldRules.length}/{worldRules.length}）
                </CardTitle>
              </CardHeader>
              <CardContent className="space-y-2.5 text-xs">
                {filteredWorldRules.length === 0 ? (
                  <p className="text-muted-foreground">暂无匹配的世界规则。</p>
                ) : (
                  filteredWorldRules.map((w) => (
                    <div key={w.id} className="space-y-1 rounded border border-border p-3">
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-1.5 font-medium">
                          <Badge variant="outline">{w.category}</Badge>
                          <span>{w.title}</span>
                          <ApprovalBadge status={w.approvalStatus} />
                        </div>
                        <ApprovalActions
                          onEdit={() => startEditWorldRule(w)}
                          onApprove={() => void setApproval("world_rule", w.id, "approved")}
                          onReject={() => void setApproval("world_rule", w.id, "rejected")}
                          onDelete={() => void handleDeleteEntity("world_rule", w.id, w.title)}
                          onEvidence={() =>
                            void openEvidence("world_rule", w.id, `世界规则：${w.title}`)
                          }
                        />
                      </div>
                      <p className="text-muted-foreground">{w.description}</p>
                      {(w.scope || w.limitations) && (
                        <div className="flex flex-wrap gap-3 pt-0.5 text-[11px] text-muted-foreground">
                          {w.scope && <span>适用范围：{w.scope}</span>}
                          {w.limitations && <span>限制：{w.limitations}</span>}
                        </div>
                      )}
                    </div>
                  ))
                )}
              </CardContent>
            </Card>

            <Card>
              <CardHeader>
                <CardTitle className="text-sm">
                  势力组织（{filteredFactions.length}/{factions.length}）
                </CardTitle>
              </CardHeader>
              <CardContent className="space-y-2.5 text-xs">
                {filteredFactions.length === 0 ? (
                  <p className="text-muted-foreground">暂无匹配的势力组织。</p>
                ) : (
                  filteredFactions.map((f) => (
                    <div key={f.id} className="space-y-1 rounded border border-border p-3">
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex flex-wrap items-center gap-2 font-medium">
                          <span>{f.name}</span>
                          <ApprovalBadge status={f.approvalStatus} />
                        </div>
                        <ApprovalActions
                          onEdit={() => startEditFaction(f)}
                          onApprove={() => void setApproval("faction", f.id, "approved")}
                          onReject={() => void setApproval("faction", f.id, "rejected")}
                          onDelete={() => void handleDeleteEntity("faction", f.id, f.name)}
                        />
                      </div>
                      <p className="text-muted-foreground">{f.description || "暂无简介"}</p>
                    </div>
                  ))
                )}
              </CardContent>
            </Card>
          </div>
        </div>
      )}

      {/* Tab 4: Timeline */}
      {tab === "timeline" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button size="sm" onClick={startNewTimeline}>
              <Plus className="h-3.5 w-3.5" />
              录入时间线事件
            </Button>
          </div>

          {timelineDraft && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {timelineDraft.id ? `编辑事件：${timelineDraft.title}` : "新增时间线事件"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setTimelineDraft(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1">
                    <label className="font-medium">事件标题 *</label>
                    <Input
                      value={timelineDraft.title}
                      onChange={(e) => setTimelineDraft({ ...timelineDraft, title: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">故事内发生时间</label>
                    <Input
                      value={timelineDraft.storyTime}
                      onChange={(e) =>
                        setTimelineDraft({
                          ...timelineDraft,
                          storyTime: e.target.value,
                          isTimeUncertain: !e.target.value.trim(),
                        })
                      }
                      placeholder="例如：大历三年秋（留空记为不确定）"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">叙述顺序编号</label>
                    <Input
                      type="number"
                      value={timelineDraft.narrativeOrder}
                      onChange={(e) =>
                        setTimelineDraft({
                          ...timelineDraft,
                          narrativeOrder: Number(e.target.value) || 0,
                        })
                      }
                    />
                  </div>
                </div>
                <div className="space-y-1">
                  <label className="font-medium">事件详情</label>
                  <Textarea
                    rows={2}
                    value={timelineDraft.description}
                    onChange={(e) =>
                      setTimelineDraft({ ...timelineDraft, description: e.target.value })
                    }
                  />
                </div>
                <div className="flex items-center justify-between">
                  <label className="inline-flex items-center gap-2 text-muted-foreground">
                    <input
                      type="checkbox"
                      checked={timelineDraft.isTimeUncertain}
                      onChange={(e) =>
                        setTimelineDraft({ ...timelineDraft, isTimeUncertain: e.target.checked })
                      }
                    />
                    标记故事内时间尚不确定
                  </label>
                  <div className="flex gap-2">
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={busy}
                      onClick={() => void handleSaveTimeline(false)}
                    >
                      <Save className="h-3.5 w-3.5" />
                      保存修改
                    </Button>
                    <Button
                      size="sm"
                      disabled={busy}
                      onClick={() => void handleSaveTimeline(true)}
                    >
                      <Check className="h-3.5 w-3.5" />
                      保存并确认
                    </Button>
                  </div>
                </div>
              </CardContent>
            </Card>
          )}

          {timeline.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : filteredTimeline.length === 0 ? (
            <EmptyFilterState />
          ) : (
            <div className="relative space-y-3 pl-5 before:absolute before:bottom-2 before:left-2 before:top-2 before:w-px before:bg-border">
              {filteredTimeline.map((ev) => (
                <div key={ev.id} className="relative">
                  <span className="absolute -left-[18px] top-4 h-2.5 w-2.5 rounded-full border-2 border-primary bg-background" />
                  <Card>
                    <CardContent className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2 font-medium">
                          <Badge variant="outline">叙述序 #{ev.narrativeOrder}</Badge>
                          <span>{ev.title}</span>
                          <Badge variant={ev.isTimeUncertain ? "warning" : "secondary"}>
                            故事时间：{ev.storyTime || "不确定"}
                          </Badge>
                          <ApprovalBadge status={ev.approvalStatus} />
                        </div>
                        <p className="mt-1 text-muted-foreground">{ev.description || "暂无详情"}</p>
                      </div>
                      <ApprovalActions
                        onEdit={() => startEditTimeline(ev)}
                        onApprove={() => void setApproval("timeline_event", ev.id, "approved")}
                        onReject={() => void setApproval("timeline_event", ev.id, "rejected")}
                        onDelete={() => void handleDeleteEntity("timeline_event", ev.id, ev.title)}
                        onEvidence={() =>
                          void openEvidence("timeline_event", ev.id, `事件：${ev.title}`)
                        }
                      />
                    </CardContent>
                  </Card>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Tab 5: Foreshadowing */}
      {tab === "foreshadowing" && (
        <div className="space-y-4">
          <div className="flex justify-end">
            <Button size="sm" onClick={startNewForeshadowing}>
              <Plus className="h-3.5 w-3.5" />
              录入伏笔
            </Button>
          </div>

          {fsDraft && (
            <Card className="border-primary/40">
              <CardHeader className="flex flex-row items-center justify-between pb-2">
                <CardTitle className="text-sm">
                  {fsDraft.id ? `编辑伏笔：${fsDraft.title}` : "新增伏笔"}
                </CardTitle>
                <Button size="sm" variant="ghost" onClick={() => setFsDraft(null)}>
                  <X className="h-3.5 w-3.5" />
                </Button>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid gap-3 md:grid-cols-3">
                  <div className="space-y-1 md:col-span-2">
                    <label className="font-medium">伏笔标题 *</label>
                    <Input
                      value={fsDraft.title}
                      onChange={(e) => setFsDraft({ ...fsDraft, title: e.target.value })}
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="font-medium">回收状态</label>
                    <select
                      value={fsDraft.status}
                      onChange={(e) => setFsDraft({ ...fsDraft, status: e.target.value })}
                      className="flex h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs"
                    >
                      {FORESHADOWING_STATUS_OPTIONS.map((opt) => (
                        <option key={opt.value} value={opt.value}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
                <div className="space-y-1">
                  <label className="font-medium">伏笔内容与预计回收线索</label>
                  <Textarea
                    rows={2}
                    value={fsDraft.description}
                    onChange={(e) => setFsDraft({ ...fsDraft, description: e.target.value })}
                  />
                </div>
                <div className="flex justify-end gap-2">
                  <Button
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    onClick={() => void handleSaveForeshadowing(false)}
                  >
                    <Save className="h-3.5 w-3.5" />
                    保存修改
                  </Button>
                  <Button
                    size="sm"
                    disabled={busy}
                    onClick={() => void handleSaveForeshadowing(true)}
                  >
                    <Check className="h-3.5 w-3.5" />
                    保存并确认
                  </Button>
                </div>
              </CardContent>
            </Card>
          )}

          {foreshadowing.length === 0 ? (
            <EmptyBibleState onGoAnalyze={() => setActivePage("analysis")} />
          ) : filteredForeshadowing.length === 0 ? (
            <EmptyFilterState />
          ) : (
            <div className="space-y-2">
              {filteredForeshadowing.map((fs) => {
                const fsMeta = getForeshadowingMeta(fs.status);
                return (
                  <Card key={fs.id}>
                    <CardContent className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2 font-medium">
                          <span>{fs.title}</span>
                          <Badge variant={fsMeta.variant}>{fsMeta.label}</Badge>
                          <ApprovalBadge status={fs.approvalStatus} />
                        </div>
                        <p className="mt-1 text-muted-foreground">{fs.description || "暂无描述"}</p>
                      </div>
                      <div className="flex flex-wrap items-center gap-1.5">
                        <select
                          aria-label="切换伏笔状态"
                          value={fs.status}
                          onChange={(e) => void handleQuickForeshadowingStatus(fs, e.target.value)}
                          className="h-8 rounded-md border border-input bg-background px-2 text-[11px]"
                        >
                          {FORESHADOWING_STATUS_OPTIONS.map((opt) => (
                            <option key={opt.value} value={opt.value}>
                              {opt.label}
                            </option>
                          ))}
                        </select>
                        <ApprovalActions
                          onEdit={() => startEditForeshadowing(fs)}
                          onApprove={() => void setApproval("foreshadowing", fs.id, "approved")}
                          onReject={() => void setApproval("foreshadowing", fs.id, "rejected")}
                          onDelete={() => void handleDeleteEntity("foreshadowing", fs.id, fs.title)}
                          onEvidence={() =>
                            void openEvidence("foreshadowing", fs.id, `伏笔：${fs.title}`)
                          }
                        />
                      </div>
                    </CardContent>
                  </Card>
                );
              })}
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
            <div className="max-h-[65vh] space-y-3 overflow-y-auto p-5 text-xs">
              {evidencePanel.items.length === 0 ? (
                <p className="py-8 text-center text-muted-foreground">该条目暂无关联原文证据。</p>
              ) : (
                evidencePanel.items.map((ev) => (
                  <div key={ev.id} className="space-y-2 rounded border border-border p-3">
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
  onEdit,
  onApprove,
  onReject,
  onDelete,
  onEvidence,
}: {
  onEdit?: () => void;
  onApprove: () => void;
  onReject: () => void;
  onDelete?: () => void;
  onEvidence?: () => void;
}) {
  return (
    <div className="flex shrink-0 items-center gap-1">
      {onEdit && (
        <Button size="sm" variant="outline" onClick={onEdit} title="编辑设定">
          <Pencil className="h-3 w-3" />
        </Button>
      )}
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
      {onDelete && (
        <Button size="sm" variant="outline" onClick={onDelete} title="彻底删除该条目">
          <Trash2 className="h-3 w-3 text-muted-foreground hover:text-red-400" />
        </Button>
      )}
    </div>
  );
}

function EmptyBibleState({ onGoAnalyze }: { onGoAnalyze: () => void }) {
  return (
    <Card>
      <CardContent className="flex flex-col items-center justify-center py-12 text-center">
        <p className="text-sm font-medium">暂无提取数据</p>
        <p className="mt-1 text-xs text-muted-foreground">
          可前往“小说分析”自动提取，或点击右上角按钮手动录入已确认设定
        </p>
        <Button className="mt-4" size="sm" onClick={onGoAnalyze}>
          前往 AI 小说分析
        </Button>
      </CardContent>
    </Card>
  );
}

function EmptyFilterState() {
  return (
    <Card>
      <CardContent className="py-10 text-center text-xs text-muted-foreground">
        未找到匹配当前搜索关键词或审核状态筛选的条目。
      </CardContent>
    </Card>
  );
}
