import type {
  CharacterDto,
  FactionDto,
  ForeshadowingDto,
  RelationshipDto,
  TimelineEventDto,
  WorldRuleDto,
} from "@/lib/ipc/types";

export type ImportanceTier = "core" | "supporting" | "minor";

export const TIER_META: Record<
  ImportanceTier,
  { label: string; variant: "default" | "secondary" | "destructive" | "outline" | "success" | "warning" }
> = {
  core: { label: "核心", variant: "default" },
  supporting: { label: "配角/常规", variant: "secondary" },
  minor: { label: "疑似龙套/低价值", variant: "outline" },
};

const GENERIC_PASSERBY_RE =
  /^(?:路人|店小二|小二|掌柜|护卫|侍卫|守门|守山弟子|外门弟子|内门弟子|围观|群众|众人|士兵|官兵|衙役|婢女|丫鬟|仆人|侍女|车夫|船夫|老者|老汉|老妇|中年男子|中年女子|黑衣人|白衣人|男子|女子|少年|少女|某|甲|乙|丙|丁|侍从|随从|家丁|门房|药童|道童|僧人|伙计|老板|妇人|汉子|大汉)/;

export function buildCharacterRelationDegree(
  relationships: RelationshipDto[]
): Map<string, number> {
  const degree = new Map<string, number>();
  for (const r of relationships) {
    if (r.approvalStatus === "rejected") continue;
    degree.set(r.sourceCharacterId, (degree.get(r.sourceCharacterId) ?? 0) + 1);
    degree.set(r.targetCharacterId, (degree.get(r.targetCharacterId) ?? 0) + 1);
  }
  return degree;
}

export function classifyCharacterTier(
  c: CharacterDto,
  relationDegree: number
): ImportanceTier {
  if (c.approvalStatus === "approved") return "core";

  const filledFields = [
    c.identity,
    c.personality,
    c.appearance,
    c.abilities,
    c.motivation,
    c.goal,
    c.background,
    c.growthArc,
    c.description,
  ].filter((v) => Boolean(v && v.trim().length > 0)).length;

  const isGenericName =
    GENERIC_PASSERBY_RE.test(c.name.trim()) ||
    /[甲乙丙丁戊]$/.test(c.name.trim());

  if (isGenericName && relationDegree === 0) {
    return "minor";
  }

  if (relationDegree >= 2 || filledFields >= 4) {
    return "core";
  }

  if (relationDegree === 0 && filledFields <= 1) {
    return "minor";
  }

  return "supporting";
}

export function classifyTextEntityTier(
  approvalStatus: string,
  description: string,
  extraLen = 0
): ImportanceTier {
  if (approvalStatus === "approved") return "core";
  const len = description.trim().length + extraLen;
  if (len >= 35) return "core";
  if (len < 12) return "minor";
  return "supporting";
}

export function tierSortRank(tier: ImportanceTier): number {
  if (tier === "core") return 0;
  if (tier === "supporting") return 1;
  return 2;
}

export function classifyWorldRuleTier(w: WorldRuleDto): ImportanceTier {
  return classifyTextEntityTier(
    w.approvalStatus,
    w.description,
    w.limitations.trim().length + w.scope.trim().length
  );
}

export function classifyFactionTier(f: FactionDto): ImportanceTier {
  return classifyTextEntityTier(f.approvalStatus, f.description);
}

export function classifyTimelineTier(ev: TimelineEventDto): ImportanceTier {
  return classifyTextEntityTier(ev.approvalStatus, ev.description, ev.storyTime ? 8 : 0);
}

export function classifyForeshadowingTier(fs: ForeshadowingDto): ImportanceTier {
  if (fs.status === "not_foreshadowing") return "minor";
  return classifyTextEntityTier(fs.approvalStatus, fs.description);
}
