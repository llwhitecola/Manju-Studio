import type {
  BodyDetails,
  EyeFeatures,
  FacialFeatures,
  HairFeatures,
  OtherVisualTraits,
  VisualColorPalette,
} from "@/lib/ipc/types";

export const VISUAL_STATUS_META: Record<
  string,
  { label: string; variant: "default" | "secondary" | "destructive" | "outline" | "success" | "warning" }
> = {
  not_created: { label: "未建立视觉档案", variant: "outline" },
  incomplete: { label: "待完善", variant: "secondary" },
  pending: { label: "待审核", variant: "warning" },
  approved: { label: "已确认", variant: "success" },
  modified: { label: "已人工修改", variant: "default" },
  rejected: { label: "已驳回", variant: "destructive" },
  conflict: { label: "存在冲突", variant: "destructive" },
};

export const LOOK_TYPE_OPTIONS: Array<{ value: string; label: string }> = [
  { value: "default", label: "默认造型" },
  { value: "daily", label: "日常造型" },
  { value: "formal", label: "正式造型" },
  { value: "combat", label: "战斗造型" },
  { value: "special", label: "特殊造型" },
  { value: "injured", label: "受伤造型" },
  { value: "transformed", label: "变身造型" },
  { value: "youth", label: "少年时期" },
  { value: "adult", label: "成年时期" },
  { value: "elder", label: "老年时期" },
  { value: "custom", label: "自定义类型" },
];

export const ASSET_TYPE_OPTIONS: Array<{ value: string; label: string }> = [
  { value: "portrait", label: "人物头像" },
  { value: "face_reference", label: "面部参考" },
  { value: "full_body_front", label: "正面全身图" },
  { value: "full_body_side", label: "侧面全身图" },
  { value: "full_body_back", label: "背面全身图" },
  { value: "turnaround", label: "三视图组合图" },
  { value: "expression", label: "表情参考" },
  { value: "costume", label: "服装参考" },
  { value: "detail", label: "细节参考" },
  { value: "color_reference", label: "配色参考" },
  { value: "pose_reference", label: "姿态参考" },
  { value: "other", label: "其他" },
];

export function labelForAssetType(value: string): string {
  return ASSET_TYPE_OPTIONS.find((o) => o.value === value)?.label ?? value;
}

export function labelForLookType(value: string): string {
  return LOOK_TYPE_OPTIONS.find((o) => o.value === value)?.label ?? value;
}

export function emptyColorPalette(): VisualColorPalette {
  return {
    primary: { name: "", hex: "" },
    secondary: { name: "", hex: "" },
    accent: { name: "", hex: "" },
    eyeColor: { name: "", hex: "" },
    hairColor: { name: "", hex: "" },
    skinColor: { name: "", hex: "" },
    outfitPrimary: { name: "", hex: "" },
  };
}

export function emptyFacialFeatures(): FacialFeatures {
  return { forehead: "", eyebrows: "", nose: "", lips: "", jawline: "", specialMarks: "" };
}

export function emptyEyeFeatures(): EyeFeatures {
  return { shape: "", pupilColor: "", pupilHex: "", gaze: "" };
}

export function emptyHairFeatures(): HairFeatures {
  return { style: "", color: "", colorHex: "", length: "", bangs: "", texture: "", accessories: "" };
}

export function emptyBodyDetails(): BodyDetails {
  return {
    shoulderWidth: "",
    waistRatio: "",
    limbRatio: "",
    muscleTone: "",
    scars: "",
    birthmarks: "",
    tattoos: "",
    otherMarks: "",
  };
}

export function emptyOtherTraits(): OtherVisualTraits {
  return {
    accessories: "",
    signatureProps: "",
    costumeDetails: "",
    signatureFeatures: "",
    forbiddenChanges: [],
  };
}
