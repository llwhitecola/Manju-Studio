import { useState } from "react";
import { AlertTriangle, CheckCircle2, Copy, Lock, Plus, Save, Star, Trash2, Unlock } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import type { CharacterVisualLookDto, CharacterVisualProfileDto } from "@/lib/ipc/types";
import {
  emptyColorPalette,
  labelForLookType,
  LOOK_TYPE_OPTIONS,
  VISUAL_STATUS_META,
} from "@/features/visual-bible/constants";

interface Props {
  projectId: string;
  characterId: string;
  profile: CharacterVisualProfileDto | null;
  looks: CharacterVisualLookDto[];
  onRefresh: () => Promise<void>;
  onError: (msg: string) => void;
  onNotice: (msg: string) => void;
}

export function CharacterLookManager({
  projectId,
  characterId,
  profile,
  looks,
  onRefresh,
  onError,
  onNotice,
}: Props) {
  const [editingId, setEditingId] = useState<string | null>(looks[0]?.id ?? null);
  const [lookName, setLookName] = useState(looks[0]?.lookName ?? "");
  const [lookType, setLookType] = useState(looks[0]?.lookType ?? "daily");
  const [ageStage, setAgeStage] = useState(looks[0]?.ageStage ?? "");
  const [chapterStart, setChapterStart] = useState(looks[0]?.chapterStart?.toString() ?? "");
  const [chapterEnd, setChapterEnd] = useState(looks[0]?.chapterEnd?.toString() ?? "");
  const [episodeStart, setEpisodeStart] = useState(looks[0]?.episodeStart?.toString() ?? "");
  const [episodeEnd, setEpisodeEnd] = useState(looks[0]?.episodeEnd?.toString() ?? "");
  const [storyStage, setStoryStage] = useState(looks[0]?.storyStage ?? "");
  const [outfit, setOutfit] = useState(looks[0]?.outfit ?? "");
  const [hairstyle, setHairstyle] = useState(looks[0]?.hairstyle ?? "");
  const [accessoriesText, setAccessoriesText] = useState((looks[0]?.accessories ?? []).join("、"));
  const [footwear, setFootwear] = useState(looks[0]?.footwear ?? "");
  const [bodyCondition, setBodyCondition] = useState(looks[0]?.bodyCondition ?? "");
  const [visualDescription, setVisualDescription] = useState(looks[0]?.visualDescription ?? "");
  const [isDefault, setIsDefault] = useState(looks[0]?.isDefault ?? looks.length === 0);
  const [saving, setSaving] = useState(false);

  const activeLook = looks.find((l) => l.id === editingId) ?? null;

  function loadLookIntoForm(l: CharacterVisualLookDto) {
    setEditingId(l.id);
    setLookName(l.lookName);
    setLookType(l.lookType);
    setAgeStage(l.ageStage);
    setChapterStart(l.chapterStart?.toString() ?? "");
    setChapterEnd(l.chapterEnd?.toString() ?? "");
    setEpisodeStart(l.episodeStart?.toString() ?? "");
    setEpisodeEnd(l.episodeEnd?.toString() ?? "");
    setStoryStage(l.storyStage);
    setOutfit(l.outfit);
    setHairstyle(l.hairstyle);
    setAccessoriesText(l.accessories.join("、"));
    setFootwear(l.footwear);
    setBodyCondition(l.bodyCondition);
    setVisualDescription(l.visualDescription);
    setIsDefault(l.isDefault);
  }

  function startNewLook(fromLook?: CharacterVisualLookDto) {
    setEditingId(null);
    setLookName(fromLook ? `${fromLook.lookName}（副本）` : "");
    setLookType(fromLook?.lookType ?? "daily");
    setAgeStage(fromLook?.ageStage ?? "");
    setChapterStart(fromLook?.chapterStart?.toString() ?? "");
    setChapterEnd(fromLook?.chapterEnd?.toString() ?? "");
    setEpisodeStart(fromLook?.episodeStart?.toString() ?? "");
    setEpisodeEnd(fromLook?.episodeEnd?.toString() ?? "");
    setStoryStage(fromLook?.storyStage ?? "");
    setOutfit(fromLook?.outfit ?? "");
    setHairstyle(fromLook?.hairstyle ?? "");
    setAccessoriesText((fromLook?.accessories ?? []).join("、"));
    setFootwear(fromLook?.footwear ?? "");
    setBodyCondition(fromLook?.bodyCondition ?? "");
    setVisualDescription(fromLook?.visualDescription ?? "");
    setIsDefault(looks.length === 0);
  }

  async function handleSaveLook() {
    setSaving(true);
    try {
      const parseNum = (s: string) => {
        const n = Number.parseInt(s.trim(), 10);
        return Number.isFinite(n) && n > 0 ? n : null;
      };
      const saved = await ipc.visualLookUpsert({
        id: editingId,
        projectId,
        characterId,
        lookName,
        lookType,
        ageStage,
        chapterStart: parseNum(chapterStart),
        chapterEnd: parseNum(chapterEnd),
        episodeStart: parseNum(episodeStart),
        episodeEnd: parseNum(episodeEnd),
        storyStage,
        outfit,
        hairstyle,
        accessories: accessoriesText
          .split(/[,，、\r\n]/)
          .map((s) => s.trim())
          .filter(Boolean),
        footwear,
        bodyCondition,
        colorPalette: activeLook?.colorPalette ?? emptyColorPalette(),
        visualDescription,
        positivePrompt: activeLook?.positivePrompt ?? "",
        negativePrompt: activeLook?.negativePrompt ?? "",
        isDefault,
      });
      setEditingId(saved.id);
      onNotice(`已保存造型「${saved.lookName}」（v${saved.version}）`);
      await onRefresh();
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleDeleteLook(id: string) {
    setSaving(true);
    try {
      await ipc.visualLookDelete(projectId, id);
      if (editingId === id) startNewLook();
      onNotice("已删除该人物造型");
      await onRefresh();
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleToggleLookLock(l: CharacterVisualLookDto) {
    setSaving(true);
    try {
      await ipc.visualLookSetLock(projectId, l.id, !l.isLocked);
      onNotice(l.isLocked ? "已解锁造型" : "已锁定造型");
      await onRefresh();
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleApproveLook(l: CharacterVisualLookDto) {
    setSaving(true);
    try {
      await ipc.visualLookApprove(projectId, l.id, "approved");
      onNotice(`已确认造型「${l.lookName}」`);
      await onRefresh();
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSaving(false);
    }
  }

  const locked = activeLook?.isLocked ?? false;

  return (
    <div className="grid gap-4 lg:grid-cols-12">
      {/* Left: Look list + Base inheritance preview */}
      <div className="space-y-4 lg:col-span-4">
        <Card>
          <CardHeader className="flex flex-row items-center justify-between pb-2">
            <div>
              <CardTitle className="text-sm">人物造型列表（{looks.length}）</CardTitle>
              <CardDescription>支持多时期、多服装、战斗/受伤状态</CardDescription>
            </div>
            <Button size="sm" onClick={() => startNewLook()}>
              <Plus className="h-3.5 w-3.5" />
              新增造型
            </Button>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            {looks.length === 0 ? (
              <div className="rounded border border-dashed border-border py-6 text-center text-muted-foreground">
                暂无造型，点击右上角「新增造型」创建第一套服装/时期造型。
              </div>
            ) : (
              looks.map((l) => {
                const stMeta = VISUAL_STATUS_META[l.approvalStatus] ?? VISUAL_STATUS_META.pending;
                return (
                  <div
                    key={l.id}
                    onClick={() => loadLookIntoForm(l)}
                    className={`cursor-pointer rounded-md border p-2.5 space-y-1 transition-colors ${
                      editingId === l.id
                        ? "border-primary bg-primary/10"
                        : "border-border hover:bg-accent/40"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-1.5">
                      <span className="font-medium truncate">{l.lookName}</span>
                      <div className="flex items-center gap-1 shrink-0">
                        {l.isDefault && (
                          <Badge variant="default" className="gap-0.5 text-[10px]">
                            <Star className="h-2.5 w-2.5" />
                            默认
                          </Badge>
                        )}
                        <Badge variant={stMeta.variant} className="text-[10px]">
                          {stMeta.label}
                        </Badge>
                      </div>
                    </div>
                    <div className="text-[11px] text-muted-foreground">
                      {labelForLookType(l.lookType)}
                      {l.chapterStart ? ` · 第${l.chapterStart}～${l.chapterEnd ?? "?"}章` : ""}
                      {l.episodeStart ? ` · 第${l.episodeStart}～${l.episodeEnd ?? "?"}集` : ""}
                    </div>
                    {l.rangeOverlapWarnings.length > 0 && (
                      <div className="flex items-center gap-1 text-[11px] text-amber-300">
                        <AlertTriangle className="h-3 w-3 shrink-0" />
                        <span>存在适用范围重叠</span>
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </CardContent>
        </Card>

        {/* Inherited base anchors preview */}
        {profile && (
          <Card>
            <CardHeader className="pb-2">
              <CardTitle className="text-xs">基础视觉继承预览（只读）</CardTitle>
            </CardHeader>
            <CardContent className="space-y-1 text-[11px] text-muted-foreground">
              <div>脸型 / 肤色：{profile.faceShape || "—"} / {profile.skinTone || "—"}</div>
              <div>瞳色 / 发色：{profile.eyes.pupilColor || "—"} / {profile.hair.color || "—"}</div>
              <div>身高 / 体型：{profile.height || "—"} / {profile.bodyType || "—"}</div>
              {profile.fixedTraits.length > 0 && (
                <div className="pt-1 text-foreground">
                  固定锚点：{profile.fixedTraits.join("；")}
                </div>
              )}
            </CardContent>
          </Card>
        )}
      </div>

      {/* Right: Look Editor */}
      <Card className="lg:col-span-8">
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-3">
          <div>
            <CardTitle className="text-sm">
              {activeLook ? `编辑造型：${activeLook.lookName}` : "新建人物造型"}
            </CardTitle>
            <CardDescription>仅填写相对基础视觉发生变化的部分，继承规则自动生效</CardDescription>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            {activeLook && (
              <>
                <Button size="sm" variant="outline" disabled={saving} onClick={() => startNewLook(activeLook)}>
                  <Copy className="h-3.5 w-3.5" />
                  复制
                </Button>
                <Button size="sm" variant="outline" disabled={saving} onClick={() => void handleToggleLookLock(activeLook)}>
                  {locked ? <Unlock className="h-3.5 w-3.5" /> : <Lock className="h-3.5 w-3.5" />}
                  {locked ? "解锁" : "锁定"}
                </Button>
                <Button size="sm" variant="secondary" disabled={saving} onClick={() => void handleApproveLook(activeLook)}>
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  确认
                </Button>
                <Button size="sm" variant="destructive" disabled={saving || locked} onClick={() => void handleDeleteLook(activeLook.id)}>
                  <Trash2 className="h-3.5 w-3.5" />
                </Button>
              </>
            )}
            <Button size="sm" disabled={saving || locked} onClick={() => void handleSaveLook()}>
              <Save className="h-3.5 w-3.5" />
              {saving ? "保存中..." : "保存造型"}
            </Button>
          </div>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          {activeLook && activeLook.rangeOverlapWarnings.length > 0 && (
            <div className="rounded border border-amber-500/40 bg-amber-500/10 p-2.5 text-amber-200 space-y-1">
              {activeLook.rangeOverlapWarnings.map((w, i) => (
                <div key={i} className="flex items-center gap-1.5">
                  <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                  <span>{w}</span>
                </div>
              ))}
            </div>
          )}

          <div className="grid gap-3 md:grid-cols-3">
            <div>
              <label className="text-muted-foreground">造型名称 *</label>
              <Input disabled={locked} value={lookName} onChange={(e) => setLookName(e.target.value)} placeholder="例如：黑衣夜战造型" />
            </div>
            <div>
              <label className="text-muted-foreground">造型类型</label>
              <select
                disabled={locked}
                value={lookType}
                onChange={(e) => setLookType(e.target.value)}
                className="flex h-9 w-full rounded-md border border-input bg-background px-3 py-1 text-xs"
              >
                {LOOK_TYPE_OPTIONS.map((o) => (
                  <option key={o.value} value={o.value}>
                    {o.label}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="text-muted-foreground">年龄阶段 / 剧情阶段</label>
              <Input disabled={locked} value={ageStage} onChange={(e) => setAgeStage(e.target.value)} placeholder="如：成年初期 / 山门之战" />
            </div>
          </div>

          <div className="grid gap-3 md:grid-cols-4">
            <div>
              <label className="text-muted-foreground">适用起始章</label>
              <Input disabled={locked} type="number" min={1} value={chapterStart} onChange={(e) => setChapterStart(e.target.value)} placeholder="1" />
            </div>
            <div>
              <label className="text-muted-foreground">适用结束章</label>
              <Input disabled={locked} type="number" min={1} value={chapterEnd} onChange={(e) => setChapterEnd(e.target.value)} placeholder="30" />
            </div>
            <div>
              <label className="text-muted-foreground">适用起始集</label>
              <Input disabled={locked} type="number" min={1} value={episodeStart} onChange={(e) => setEpisodeStart(e.target.value)} placeholder="1" />
            </div>
            <div>
              <label className="text-muted-foreground">适用结束集</label>
              <Input disabled={locked} type="number" min={1} value={episodeEnd} onChange={(e) => setEpisodeEnd(e.target.value)} placeholder="5" />
            </div>
          </div>

          <div className="grid gap-3 md:grid-cols-2">
            <div>
              <label className="text-muted-foreground">服装描述</label>
              <Input disabled={locked} value={outfit} onChange={(e) => setOutfit(e.target.value)} placeholder="如：玄黑紧身作战服、束腰护甲" />
            </div>
            <div>
              <label className="text-muted-foreground">发型变化（留空则继承基础发型）</label>
              <Input disabled={locked} value={hairstyle} onChange={(e) => setHairstyle(e.target.value)} placeholder="如：束发散落几缕碎发" />
            </div>
            <div>
              <label className="text-muted-foreground">饰品（顿号分隔）</label>
              <Input disabled={locked} value={accessoriesText} onChange={(e) => setAccessoriesText(e.target.value)} placeholder="暗皮护腕、玉佩" />
            </div>
            <div>
              <label className="text-muted-foreground">鞋履</label>
              <Input disabled={locked} value={footwear} onChange={(e) => setFootwear(e.target.value)} placeholder="玄色短战靴" />
            </div>
            <div>
              <label className="text-muted-foreground">身体状态</label>
              <Input disabled={locked} value={bodyCondition} onChange={(e) => setBodyCondition(e.target.value)} placeholder="完好 / 左臂绷带 / 衣襟染血" />
            </div>
            <div>
              <label className="text-muted-foreground">剧情阶段说明</label>
              <Input disabled={locked} value={storyStage} onChange={(e) => setStoryStage(e.target.value)} placeholder="如：青云山试炼夜袭" />
            </div>
          </div>

          <div>
            <label className="text-muted-foreground">造型完整视觉描述</label>
            <textarea
              disabled={locked}
              rows={3}
              value={visualDescription}
              onChange={(e) => setVisualDescription(e.target.value)}
              placeholder="综合描述该套造型的整体观感与细节变化..."
              className="mt-1 w-full rounded-md border border-input bg-background p-2 text-xs"
            />
          </div>

          <label className="flex items-center gap-2 pt-1">
            <input
              disabled={locked}
              type="checkbox"
              checked={isDefault}
              onChange={(e) => setIsDefault(e.target.checked)}
              className="accent-primary"
            />
            设为该人物的默认造型
          </label>
        </CardContent>
      </Card>
    </div>
  );
}
