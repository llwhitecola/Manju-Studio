import { describe, expect, it } from "vitest";
import {
  ASSET_TYPE_OPTIONS,
  LOOK_TYPE_OPTIONS,
  VISUAL_STATUS_META,
  emptyColorPalette,
  emptyOtherTraits,
  labelForAssetType,
  labelForLookType,
} from "./constants";
import {
  CharacterVisualOverviewItemSchema,
  SceneCharacterRefSchema,
  SceneItemSchema,
} from "@/lib/ipc/types";

describe("Character Visual Bible constants and DTO schemas", () => {
  it("resolves Chinese labels for asset and look types with fallback", () => {
    expect(labelForAssetType("turnaround")).toBe("三视图组合图");
    expect(labelForAssetType("unknown_custom")).toBe("unknown_custom");
    expect(labelForLookType("combat")).toBe("战斗造型");
    expect(labelForLookType("my_stage")).toBe("my_stage");
    expect(ASSET_TYPE_OPTIONS.length).toBeGreaterThanOrEqual(10);
    expect(LOOK_TYPE_OPTIONS.length).toBeGreaterThanOrEqual(10);
    expect(VISUAL_STATUS_META.approved.label).toBe("已确认");
    expect(VISUAL_STATUS_META.conflict.variant).toBe("destructive");
  });

  it("constructs clean empty palette and traits defaults", () => {
    const palette = emptyColorPalette();
    expect(palette.primary.hex).toBe("");
    expect(palette.outfitPrimary.name).toBe("");
    const traits = emptyOtherTraits();
    expect(traits.forbiddenChanges).toEqual([]);
  });

  it("parses CharacterVisualOverviewItem and SceneItem with characterRefs", () => {
    const item = CharacterVisualOverviewItemSchema.parse({
      characterId: "char-1",
      name: "林渊",
      aliases: ["阿渊"],
      gender: "男",
      age: "18",
      identity: "外门弟子",
      firstChapterId: "ch-1",
      firstChapterNumber: 1,
      lastChapterId: "ch-10",
      hasVisualProfile: true,
      apparentAge: "18",
      defaultLookId: "look-1",
      defaultLookName: "青衫日常",
      portraitAssetId: "asset-1",
      portraitRelativePath: "bible/visual/characters/char-1/portrait.png",
      lookCount: 2,
      assetCount: 3,
      visualStatus: "approved",
      completionPercent: 92,
      isLocked: true,
      updatedAt: "2026-12-17T08:00:00Z",
    });
    expect(item.isLocked).toBe(true);
    expect(item.completionPercent).toBe(92);

    const ref = SceneCharacterRefSchema.parse({
      characterId: "char-1",
      characterName: "林渊",
      lookId: "look-1",
    });
    expect(ref.lookId).toBe("look-1");

    const scene = SceneItemSchema.parse({
      sceneNumber: 1,
      location: "青云山门",
      timeDescription: "清晨",
      characters: ["林渊"],
      characterRefs: [ref],
      sceneDescription: "林渊拾级而上",
      actions: [],
      expressions: [],
      dialogues: [],
      narration: [],
      innerMonologue: [],
      emotionCues: [],
      soundEffects: [],
      transition: "切至",
      transitionSecs: 1,
      pauseSecs: 1,
      estimatedDurationSecs: 15,
    });
    expect(scene.characterRefs).toHaveLength(1);
  });
});
