import { useMemo } from "react";
import type { CharacterDto, RelationshipDto } from "@/lib/ipc/types";

interface RelationshipSvgGraphProps {
  characters: CharacterDto[];
  relationships: RelationshipDto[];
  selectedCharacterId: string | null;
  onSelectCharacter: (id: string | null) => void;
  chapterFilter: number | null;
}

function edgeColor(relType: string): string {
  if (/敌|仇|反派|对立|死敌/.test(relType)) return "#f87171";
  if (/情|爱|恋|夫妻|道侣|喜欢/.test(relType)) return "#f472b6";
  if (/师|徒|亲|父|母|兄|弟|姐|妹|家族/.test(relType)) return "#34d399";
  if (/友|盟|合作|同伴|伙伴/.test(relType)) return "#60a5fa";
  return "#818cf8";
}

export function RelationshipSvgGraph({
  characters,
  relationships,
  selectedCharacterId,
  onSelectCharacter,
  chapterFilter,
}: RelationshipSvgGraphProps) {
  const activeRels = useMemo(() => {
    return relationships.filter((r) => {
      if (r.approvalStatus === "rejected") return false;
      if (chapterFilter !== null) {
        if (r.validFromChapter !== null && r.validFromChapter > chapterFilter) return false;
        if (r.validToChapter !== null && r.validToChapter < chapterFilter) return false;
      }
      return true;
    });
  }, [relationships, chapterFilter]);

  // Prioritize characters that participate in active relationships (up to 16 nodes)
  const nodes = useMemo(() => {
    const degree = new Map<string, number>();
    for (const r of activeRels) {
      degree.set(r.sourceCharacterId, (degree.get(r.sourceCharacterId) ?? 0) + 1);
      degree.set(r.targetCharacterId, (degree.get(r.targetCharacterId) ?? 0) + 1);
    }
    return [...characters]
      .filter((c) => c.approvalStatus !== "rejected")
      .sort((a, b) => (degree.get(b.id) ?? 0) - (degree.get(a.id) ?? 0))
      .slice(0, 16);
  }, [characters, activeRels]);

  const cx = 360;
  const cy = 165;
  const rx = 250;
  const ry = 122;

  const coords = useMemo(() => {
    const map = new Map<string, { x: number; y: number; name: string; count: number }>();
    const countMap = new Map<string, number>();
    for (const r of activeRels) {
      countMap.set(r.sourceCharacterId, (countMap.get(r.sourceCharacterId) ?? 0) + 1);
      countMap.set(r.targetCharacterId, (countMap.get(r.targetCharacterId) ?? 0) + 1);
    }
    nodes.forEach((n, idx) => {
      const angle = (2 * Math.PI * idx) / Math.max(nodes.length, 1) - Math.PI / 2;
      map.set(n.id, {
        x: cx + rx * Math.cos(angle),
        y: cy + ry * Math.sin(angle),
        name: n.name,
        count: countMap.get(n.id) ?? 0,
      });
    });
    return map;
  }, [nodes, activeRels]);

  // Group parallel edges between the same unordered pair so curves don't overlap
  const edgeIndexMap = useMemo(() => {
    const pairCounts = new Map<string, number>();
    const idxMap = new Map<string, { index: number; total: number }>();
    for (const r of activeRels) {
      const key = [r.sourceCharacterId, r.targetCharacterId].sort().join("::");
      pairCounts.set(key, (pairCounts.get(key) ?? 0) + 1);
    }
    const seen = new Map<string, number>();
    for (const r of activeRels) {
      const key = [r.sourceCharacterId, r.targetCharacterId].sort().join("::");
      const i = seen.get(key) ?? 0;
      seen.set(key, i + 1);
      idxMap.set(r.id, { index: i, total: pairCounts.get(key) ?? 1 });
    }
    return idxMap;
  }, [activeRels]);

  return (
    <div className="space-y-2">
      <svg
        viewBox="0 0 720 330"
        className="h-72 w-full rounded-md border border-border bg-background/60 select-none"
      >
        <defs>
          <marker
            id="rel-arrow"
            viewBox="0 0 10 10"
            refX="8"
            refY="5"
            markerWidth="5"
            markerHeight="5"
            orient="auto-start-reverse"
          >
            <path d="M 0 1 L 10 5 L 0 9 z" fill="#94a3b8" />
          </marker>
        </defs>

        {activeRels.map((rel) => {
          const a = coords.get(rel.sourceCharacterId);
          const b = coords.get(rel.targetCharacterId);
          if (!a || !b) return null;

          const isHighlighted =
            !selectedCharacterId ||
            rel.sourceCharacterId === selectedCharacterId ||
            rel.targetCharacterId === selectedCharacterId;
          const color = edgeColor(rel.relationshipType);
          const meta = edgeIndexMap.get(rel.id) ?? { index: 0, total: 1 };

          const dx = b.x - a.x;
          const dy = b.y - a.y;
          const dist = Math.hypot(dx, dy) || 1;
          // Trim line ends so they stop at node circle perimeter
          const pad = 26;
          const sx = a.x + (dx / dist) * pad;
          const sy = a.y + (dy / dist) * pad;
          const tx = b.x - (dx / dist) * pad;
          const ty = b.y - (dy / dist) * pad;

          const offsetFactor = (meta.index - (meta.total - 1) / 2) * 28;
          const nx = -dy / dist;
          const ny = dx / dist;
          const ctrlX = (sx + tx) / 2 + nx * offsetFactor;
          const ctrlY = (sy + ty) / 2 + ny * offsetFactor;

          const labelX = 0.25 * sx + 0.5 * ctrlX + 0.25 * tx;
          const labelY = 0.25 * sy + 0.5 * ctrlY + 0.25 * ty;

          return (
            <g key={rel.id} opacity={isHighlighted ? 0.95 : 0.16}>
              <path
                d={`M ${sx} ${sy} Q ${ctrlX} ${ctrlY} ${tx} ${ty}`}
                fill="none"
                stroke={color}
                strokeWidth={selectedCharacterId && isHighlighted ? 2.2 : 1.5}
                markerEnd="url(#rel-arrow)"
              />
              <rect
                x={labelX - 24}
                y={labelY - 9}
                width={48}
                height={15}
                rx={4}
                fill="#0f172a"
                fillOpacity={0.82}
              />
              <text
                x={labelX}
                y={labelY + 2}
                textAnchor="middle"
                fill={color}
                fontSize="10"
                fontWeight="500"
              >
                {rel.relationshipType.slice(0, 5)}
              </text>
            </g>
          );
        })}

        {Array.from(coords.entries()).map(([id, pos]) => {
          const isSelected = selectedCharacterId === id;
          const isConnected =
            !selectedCharacterId ||
            isSelected ||
            activeRels.some(
              (r) =>
                (r.sourceCharacterId === selectedCharacterId && r.targetCharacterId === id) ||
                (r.targetCharacterId === selectedCharacterId && r.sourceCharacterId === id)
            );

          return (
            <g
              key={id}
              className="cursor-pointer"
              opacity={isConnected ? 1 : 0.3}
              onClick={() => onSelectCharacter(isSelected ? null : id)}
            >
              <circle
                cx={pos.x}
                cy={pos.y}
                r={isSelected ? 25 : 22}
                fill={isSelected ? "#312e81" : "#1e293b"}
                stroke={isSelected ? "#a5b4fc" : "#6366f1"}
                strokeWidth={isSelected ? 2.6 : 1.8}
              />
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
              {pos.count > 0 && (
                <text
                  x={pos.x}
                  y={pos.y + 34}
                  textAnchor="middle"
                  fill="#94a3b8"
                  fontSize="9"
                >
                  {pos.count} 条关系
                </text>
              )}
            </g>
          );
        })}
      </svg>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
        <div className="flex flex-wrap items-center gap-3">
          <span>点击人物节点可高亮并筛选该人物关系（再次点击取消）</span>
          <span className="inline-flex items-center gap-1">
            <span className="h-2 w-2 rounded-full bg-emerald-400" /> 师徒/亲属
          </span>
          <span className="inline-flex items-center gap-1">
            <span className="h-2 w-2 rounded-full bg-blue-400" /> 友盟/合作
          </span>
          <span className="inline-flex items-center gap-1">
            <span className="h-2 w-2 rounded-full bg-pink-400" /> 情感
          </span>
          <span className="inline-flex items-center gap-1">
            <span className="h-2 w-2 rounded-full bg-red-400" /> 敌对
          </span>
        </div>
        <span>
          展示前 {nodes.length} 位核心人物 · 当前生效关系 {activeRels.length} 条
        </span>
      </div>
    </div>
  );
}
