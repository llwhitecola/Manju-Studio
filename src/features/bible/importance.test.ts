import { describe, expect, it } from "vitest";
import { classifyCharacterTier, classifyTextEntityTier } from "./importance";
import type { CharacterDto } from "@/lib/ipc/types";

function makeChar(overrides: Partial<CharacterDto>): CharacterDto {
  return {
    id: "c1",
    name: "林渊",
    aliases: [],
    gender: null,
    age: null,
    identity: null,
    description: "",
    personality: "",
    background: "",
    abilities: "",
    factionId: null,
    motivation: "",
    goal: "",
    growthArc: "",
    appearance: "",
    currentStatus: "",
    firstChapterId: null,
    lastChapterId: null,
    approvalStatus: "pending",
    updatedAt: "2026-12-18T00:00:00Z",
    ...overrides,
  };
}

describe("Story Bible importance tier classification", () => {
  it("classifies generic passersby with no relations as minor", () => {
    expect(classifyCharacterTier(makeChar({ name: "店小二", identity: "酒楼伙计" }), 0)).toBe("minor");
    expect(classifyCharacterTier(makeChar({ name: "守门弟子甲" }), 0)).toBe("minor");
    expect(classifyCharacterTier(makeChar({ name: "围观群众" }), 0)).toBe("minor");
  });

  it("classifies approved or high-connectivity/rich characters as core", () => {
    expect(classifyCharacterTier(makeChar({ name: "林渊", approvalStatus: "approved" }), 0)).toBe("core");
    expect(classifyCharacterTier(makeChar({ name: "苏清雪" }), 2)).toBe("core");
    expect(
      classifyCharacterTier(
        makeChar({
          name: "玄机子",
          identity: "青云宗长老",
          personality: "深沉",
          appearance: "白须道袍",
          abilities: "阵法大师",
        }),
        0
      )
    ).toBe("core");
  });

  it("classifies short pending text entries as minor", () => {
    expect(classifyTextEntityTier("pending", "简短")).toBe("minor");
    expect(classifyTextEntityTier("approved", "简短")).toBe("core");
  });
});
