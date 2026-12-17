import { useEffect, useState } from "react";
import { CheckCircle2, Lock, Save, Unlock } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  CharacterVisualOverviewItem,
  CharacterVisualProfileDto,
  ColorSwatch,
  VisualColorPalette,
  VisualLockedSections,
} from "@/lib/ipc/types";
import {
  emptyBodyDetails,
  emptyColorPalette,
  emptyEyeFeatures,
  emptyFacialFeatures,
  emptyHairFeatures,
  emptyOtherTraits,
  VISUAL_STATUS_META,
} from "@/features/visual-bible/constants";

interface Props {
  projectId: string;
  character: CharacterVisualOverviewItem;
  profile: CharacterVisualProfileDto | null;
  onSaved: (updated: CharacterVisualProfileDto) => Promise<void>;
  onError: (msg: string) => void;
  onNotice: (msg: string) => void;
}

function linesToArray(raw: string): string[] {
  return raw
    .split(/\r?\n|[,，、]/)
    .map((s) => s.trim())
    .filter(Boolean);
}

export function VisualProfileEditor({
  projectId,
  character,
  profile,
  onSaved,
  onError,
  onNotice,
}: Props) {
  const [apparentAge, setApparentAge] = useState("");
  const [genderExpression, setGenderExpression] = useState("");
  const [height, setHeight] = useState("");
  const [bodyType, setBodyType] = useState("");
  const [bodyProportions, setBodyProportions] = useState("");
  const [temperament, setTemperament] = useState("");
  const [silhouette, setSilhouette] = useState("");
  const [visualStyle, setVisualStyle] = useState("");
  const [faceShape, setFaceShape] = useState("");
  const [skinTone, setSkinTone] = useState("");
  const [facialFeatures, setFacialFeatures] = useState(emptyFacialFeatures());
  const [eyes, setEyes] = useState(emptyEyeFeatures());
  const [hair, setHair] = useState(emptyHairFeatures());
  const [bodyDetails, setBodyDetails] = useState(emptyBodyDetails());
  const [colorPalette, setColorPalette] = useState<VisualColorPalette>(emptyColorPalette());
  const [fixedTraitsText, setFixedTraitsText] = useState("");
  const [variableTraitsText, setVariableTraitsText] = useState("");
  const [distinctiveText, setDistinctiveText] = useState("");
  const [otherTraits, setOtherTraits] = useState(emptyOtherTraits());
  const [forbiddenText, setForbiddenText] = useState("");
  const [visualDescription, setVisualDescription] = useState("");
  const [positivePrompt, setPositivePrompt] = useState("");
  const [negativePrompt, setNegativePrompt] = useState("");
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setApparentAge(profile?.apparentAge ?? character.age ?? "");
    setGenderExpression(profile?.genderExpression ?? character.gender ?? "");
    setHeight(profile?.height ?? "");
    setBodyType(profile?.bodyType ?? "");
    setBodyProportions(profile?.bodyProportions ?? "");
    setTemperament(profile?.temperament ?? "");
    setSilhouette(profile?.silhouette ?? "");
    setVisualStyle(profile?.visualStyle ?? "");
    setFaceShape(profile?.faceShape ?? "");
    setSkinTone(profile?.skinTone ?? "");
    setFacialFeatures(profile?.facialFeatures ?? emptyFacialFeatures());
    setEyes(profile?.eyes ?? emptyEyeFeatures());
    setHair(profile?.hair ?? emptyHairFeatures());
    setBodyDetails(profile?.bodyDetails ?? emptyBodyDetails());
    setColorPalette(profile?.colorPalette ?? emptyColorPalette());
    setFixedTraitsText((profile?.fixedTraits ?? []).join("\n"));
    setVariableTraitsText((profile?.variableTraits ?? []).join("\n"));
    setDistinctiveText((profile?.distinctiveFeatures ?? []).join("、"));
    setOtherTraits(profile?.otherTraits ?? emptyOtherTraits());
    setForbiddenText((profile?.otherTraits?.forbiddenChanges ?? []).join("\n"));
    setVisualDescription(profile?.visualDescription ?? profile?.originalAppearance ?? "");
    setPositivePrompt(profile?.positivePrompt ?? "");
    setNegativePrompt(profile?.negativePrompt ?? "");
    setDirty(false);
  }, [profile, character.characterId, character.age, character.gender]);

  const isLocked = profile?.isLocked ?? false;
  const statusMeta =
    VISUAL_STATUS_META[profile?.approvalStatus ?? "not_created"] ?? VISUAL_STATUS_META.pending;

  function markDirty<T>(setter: (v: T) => void) {
    return (v: T) => {
      setter(v);
      setDirty(true);
    };
  }

  function updateSwatch(key: keyof VisualColorPalette, patch: Partial<ColorSwatch>) {
    setColorPalette((prev) => ({ ...prev, [key]: { ...prev[key], ...patch } }));
    setDirty(true);
  }

  async function handleSave() {
    setSaving(true);
    try {
      const saved = await ipc.visualProfileUpsert({
        projectId,
        characterId: character.characterId,
        apparentAge,
        genderExpression,
        height,
        bodyType,
        bodyProportions,
        temperament,
        silhouette,
        faceShape,
        facialFeatures,
        eyes,
        hair,
        bodyDetails,
        skinTone,
        distinctiveFeatures: linesToArray(distinctiveText),
        colorPalette,
        fixedTraits: linesToArray(fixedTraitsText),
        variableTraits: linesToArray(variableTraitsText),
        otherTraits: {
          ...otherTraits,
          forbiddenChanges: linesToArray(forbiddenText),
        },
        visualStyle,
        visualDescription,
        positivePrompt,
        negativePrompt,
        evidence: profile?.evidence ?? [],
        changeReason: profile ? "人工更新人物基础视觉设定" : "建立人物基础视觉档案",
      });
      setDirty(false);
      onNotice(`已保存「${character.name}」的基础视觉档案（v${saved.version}）`);
      await onSaved(saved);
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleApprove(status: string) {
    if (!profile) return;
    setSaving(true);
    try {
      const updated = await ipc.visualProfileApprove(projectId, character.characterId, status);
      onNotice(`已更新审核状态为「${VISUAL_STATUS_META[status]?.label ?? status}」`);
      await onSaved(updated);
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleToggleLock(locked: boolean, sections?: VisualLockedSections) {
    if (!profile) return;
    setSaving(true);
    try {
      const updated = await ipc.visualProfileSetLock(
        projectId,
        character.characterId,
        locked,
        sections
      );
      onNotice(locked ? "已锁定人物基础视觉设定（AI 不可自动覆盖）" : "已解锁人物基础视觉设定");
      await onSaved(updated);
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-card p-3 text-xs">
        <div className="flex flex-wrap items-center gap-2">
          <Badge variant={statusMeta.variant}>{statusMeta.label}</Badge>
          {profile && <Badge variant="outline">v{profile.version}</Badge>}
          {isLocked && (
            <Badge variant="warning" className="gap-1">
              <Lock className="h-3 w-3" />
              已锁定
            </Badge>
          )}
          {dirty && <Badge variant="warning">有未保存修改</Badge>}
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {profile && (
            <>
              <Button
                size="sm"
                variant="outline"
                disabled={saving}
                onClick={() => void handleToggleLock(!isLocked)}
              >
                {isLocked ? <Unlock className="h-3.5 w-3.5" /> : <Lock className="h-3.5 w-3.5" />}
                {isLocked ? "解锁档案" : "锁定防覆盖"}
              </Button>
              <Button
                size="sm"
                variant="secondary"
                disabled={saving}
                onClick={() => void handleApprove("approved")}
              >
                <CheckCircle2 className="h-3.5 w-3.5" />
                确认通过
              </Button>
              <Button
                size="sm"
                variant="outline"
                disabled={saving}
                onClick={() => void handleApprove("rejected")}
              >
                驳回
              </Button>
            </>
          )}
          <Button size="sm" disabled={saving || isLocked} onClick={() => void handleSave()}>
            <Save className="h-3.5 w-3.5" />
            {saving ? "保存中..." : profile ? "保存视觉档案" : "创建视觉档案"}
          </Button>
        </div>
      </div>

      {/* Original Story Bible Info (Read-Only Reference) */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">关联原著人物档案（只读引用 · 不覆盖原著年龄与身份）</CardTitle>
          <CardDescription>
            ID: {character.characterId} · 别名：{character.aliases.join("、") || "无"} · 原著年龄：
            {character.age ?? "未知"} · 身份：{character.identity ?? "未定"}
          </CardDescription>
        </CardHeader>
        {profile?.originalAppearance && (
          <CardContent className="text-xs text-muted-foreground">
            原著外貌摘录：{profile.originalAppearance}
          </CardContent>
        )}
      </Card>

      {/* A. Overall */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">A. 整体特征</CardTitle>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-4 text-xs">
          <div>
            <label className="text-muted-foreground">外观年龄</label>
            <Input disabled={isLocked} value={apparentAge} onChange={(e) => markDirty(setApparentAge)(e.target.value)} placeholder="如：20 岁" />
          </div>
          <div>
            <label className="text-muted-foreground">性别表现</label>
            <Input disabled={isLocked} value={genderExpression} onChange={(e) => markDirty(setGenderExpression)(e.target.value)} placeholder="如：俊朗青年男性" />
          </div>
          <div>
            <label className="text-muted-foreground">身高</label>
            <Input disabled={isLocked} value={height} onChange={(e) => markDirty(setHeight)(e.target.value)} placeholder="如：185 cm" />
          </div>
          <div>
            <label className="text-muted-foreground">体型</label>
            <Input disabled={isLocked} value={bodyType} onChange={(e) => markDirty(setBodyType)(e.target.value)} placeholder="如：修长精干" />
          </div>
          <div>
            <label className="text-muted-foreground">身材比例</label>
            <Input disabled={isLocked} value={bodyProportions} onChange={(e) => markDirty(setBodyProportions)(e.target.value)} placeholder="如：八头身、窄腰宽肩" />
          </div>
          <div>
            <label className="text-muted-foreground">整体气质</label>
            <Input disabled={isLocked} value={temperament} onChange={(e) => markDirty(setTemperament)(e.target.value)} placeholder="如：冷峻沉稳" />
          </div>
          <div>
            <label className="text-muted-foreground">人物轮廓特征</label>
            <Input disabled={isLocked} value={silhouette} onChange={(e) => markDirty(setSilhouette)(e.target.value)} placeholder="如：利落剑客长袍" />
          </div>
          <div>
            <label className="text-muted-foreground">视觉风格定位</label>
            <Input disabled={isLocked} value={visualStyle} onChange={(e) => markDirty(setVisualStyle)(e.target.value)} placeholder="如：国风仙侠厚涂" />
          </div>
        </CardContent>
      </Card>

      {/* B & C. Face & Hair */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">B. 面部与眼睛特征</CardTitle>
          </CardHeader>
          <CardContent className="grid gap-2.5 sm:grid-cols-2 text-xs">
            <div>
              <label className="text-muted-foreground">脸型</label>
              <Input disabled={isLocked} value={faceShape} onChange={(e) => markDirty(setFaceShape)(e.target.value)} placeholder="如：棱角分明瓜子脸" />
            </div>
            <div>
              <label className="text-muted-foreground">肤色</label>
              <Input disabled={isLocked} value={skinTone} onChange={(e) => markDirty(setSkinTone)(e.target.value)} placeholder="如：冷白微麦" />
            </div>
            <div>
              <label className="text-muted-foreground">眼型</label>
              <Input disabled={isLocked} value={eyes.shape} onChange={(e) => { setEyes({ ...eyes, shape: e.target.value }); setDirty(true); }} placeholder="如：细长凤眼" />
            </div>
            <div>
              <label className="text-muted-foreground">瞳孔颜色 / HEX</label>
              <div className="flex gap-1.5">
                <Input disabled={isLocked} value={eyes.pupilColor} onChange={(e) => { setEyes({ ...eyes, pupilColor: e.target.value }); setDirty(true); }} placeholder="深棕色" />
                <Input disabled={isLocked} value={eyes.pupilHex} onChange={(e) => { setEyes({ ...eyes, pupilHex: e.target.value }); setDirty(true); }} placeholder="#3B281E" className="w-24 font-mono" />
              </div>
            </div>
            <div>
              <label className="text-muted-foreground">眉毛 / 鼻型</label>
              <Input disabled={isLocked} value={facialFeatures.eyebrows} onChange={(e) => { setFacialFeatures({ ...facialFeatures, eyebrows: e.target.value }); setDirty(true); }} placeholder="如：剑眉星目" />
            </div>
            <div>
              <label className="text-muted-foreground">面部特殊标志</label>
              <Input disabled={isLocked} value={facialFeatures.specialMarks} onChange={(e) => { setFacialFeatures({ ...facialFeatures, specialMarks: e.target.value }); setDirty(true); }} placeholder="如：左眉上方浅色旧疤" />
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">C. 头发与身体标志</CardTitle>
          </CardHeader>
          <CardContent className="grid gap-2.5 sm:grid-cols-2 text-xs">
            <div>
              <label className="text-muted-foreground">发型</label>
              <Input disabled={isLocked} value={hair.style} onChange={(e) => { setHair({ ...hair, style: e.target.value }); setDirty(true); }} placeholder="如：高马尾碎刘海" />
            </div>
            <div>
              <label className="text-muted-foreground">发色 / HEX</label>
              <div className="flex gap-1.5">
                <Input disabled={isLocked} value={hair.color} onChange={(e) => { setHair({ ...hair, color: e.target.value }); setDirty(true); }} placeholder="纯黑" />
                <Input disabled={isLocked} value={hair.colorHex} onChange={(e) => { setHair({ ...hair, colorHex: e.target.value }); setDirty(true); }} placeholder="#181A20" className="w-24 font-mono" />
              </div>
            </div>
            <div>
              <label className="text-muted-foreground">头发长度 / 刘海</label>
              <Input disabled={isLocked} value={hair.length} onChange={(e) => { setHair({ ...hair, length: e.target.value }); setDirty(true); }} placeholder="如：过肩直发" />
            </div>
            <div>
              <label className="text-muted-foreground">发饰</label>
              <Input disabled={isLocked} value={hair.accessories} onChange={(e) => { setHair({ ...hair, accessories: e.target.value }); setDirty(true); }} placeholder="如：墨玉发冠" />
            </div>
            <div>
              <label className="text-muted-foreground">伤疤 / 胎记 / 纹身</label>
              <Input disabled={isLocked} value={bodyDetails.scars} onChange={(e) => { setBodyDetails({ ...bodyDetails, scars: e.target.value }); setDirty(true); }} placeholder="如：左肩旧剑伤" />
            </div>
            <div>
              <label className="text-muted-foreground">标志性特征（顿号分隔）</label>
              <Input disabled={isLocked} value={distinctiveText} onChange={(e) => markDirty(setDistinctiveText)(e.target.value)} placeholder="左眉旧疤、青铜断剑" />
            </div>
          </CardContent>
        </Card>
      </div>

      {/* E. Color Palette */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">D. 人物色彩设定（支持 HEX 色值，如 #20242C）</CardTitle>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-4 text-xs">
          {(
            [
              ["primary", "主色"],
              ["secondary", "辅助色"],
              ["accent", "强调色"],
              ["outfitPrimary", "服装主色"],
            ] as const
          ).map(([key, label]) => {
            const sw = colorPalette[key];
            return (
              <div key={key} className="space-y-1">
                <label className="flex items-center gap-1.5 text-muted-foreground">
                  <span
                    className="inline-block h-3.5 w-3.5 rounded border border-border"
                    style={{ backgroundColor: /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(sw.hex) ? sw.hex : "transparent" }}
                  />
                  {label}
                </label>
                <div className="flex gap-1.5">
                  <Input disabled={isLocked} value={sw.name} onChange={(e) => updateSwatch(key, { name: e.target.value })} placeholder="颜色名" />
                  <Input disabled={isLocked} value={sw.hex} onChange={(e) => updateSwatch(key, { hex: e.target.value })} placeholder="#20242C" className="w-24 font-mono" />
                </div>
              </div>
            );
          })}
        </CardContent>
      </Card>

      {/* Fixed Identity Anchors vs Variable Traits */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">固定视觉特征（Identity Anchors，跨造型保持一致）</CardTitle>
            <CardDescription>每行一条，例如脸型、瞳色、发色、伤疤等不可轻易改变的特征</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <textarea
              disabled={isLocked}
              rows={4}
              value={fixedTraitsText}
              onChange={(e) => markDirty(setFixedTraitsText)(e.target.value)}
              placeholder={"黑色长发\n深棕色瞳孔\n左眉上方浅色旧疤"}
              className="w-full rounded-md border border-input bg-background p-2.5 text-xs"
            />
            <div>
              <label className="text-muted-foreground">禁止随意改变的约束（每行一条）</label>
              <textarea
                disabled={isLocked}
                rows={2}
                value={forbiddenText}
                onChange={(e) => markDirty(setForbiddenText)(e.target.value)}
                placeholder="不可去掉左眉伤疤"
                className="mt-1 w-full rounded-md border border-input bg-background p-2 text-xs"
              />
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">可变视觉特征与综合视觉描述</CardTitle>
            <CardDescription>可变外观由「造型管理」覆盖，不破坏人物基础设定</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <textarea
              disabled={isLocked}
              rows={2}
              value={variableTraitsText}
              onChange={(e) => markDirty(setVariableTraitsText)(e.target.value)}
              placeholder="不同时期服装、战斗伤痕、配饰变化"
              className="w-full rounded-md border border-input bg-background p-2 text-xs"
            />
            <div>
              <label className="text-muted-foreground">完整人物视觉描述</label>
              <textarea
                disabled={isLocked}
                rows={3}
                value={visualDescription}
                onChange={(e) => markDirty(setVisualDescription)(e.target.value)}
                placeholder="综合描述人物整体外观、气质与标志性视觉元素..."
                className="mt-1 w-full rounded-md border border-input bg-background p-2 text-xs"
              />
            </div>
          </CardContent>
        </Card>
      </div>

      {/* AI Evidence if extracted */}
      {profile && profile.evidence.length > 0 && (
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">视觉属性来源与原著证据（共 {profile.evidence.length} 条）</CardTitle>
          </CardHeader>
          <CardContent className="space-y-1.5 text-xs">
            {profile.evidence.map((ev, idx) => (
              <div key={idx} className="flex flex-wrap items-center justify-between gap-2 rounded border border-border/60 bg-background/40 px-2.5 py-1.5">
                <div>
                  <span className="font-medium">{ev.field}</span>：{ev.value}
                  {ev.quote && (
                    <span className="ml-2 text-muted-foreground">「{ev.quote}」</span>
                  )}
                </div>
                <Badge variant={ev.source === "novel_explicit" ? "success" : ev.source === "ai_inferred" ? "warning" : "outline"}>
                  {ev.source === "novel_explicit"
                    ? "原著明确"
                    : ev.source === "ai_inferred"
                      ? "AI 推测"
                      : ev.source === "confirmed"
                        ? "已确认"
                        : "人工设定"}
                </Badge>
              </div>
            ))}
          </CardContent>
        </Card>
      )}
    </div>
  );
}
