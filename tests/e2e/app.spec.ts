import { expect, test } from "@playwright/test";
import { installMockTauriIpc } from "./mockTauriIpc";

test.describe("Manju Studio Core UI E2E (Mock IPC)", () => {
  test("1. First-run wizard completes 3-step onboarding and updates privacy mode", async ({ page }) => {
    await installMockTauriIpc(page, { onboardingCompleted: false });
    await page.goto("/");

    await expect(page.getByText("欢迎使用 Manju Studio")).toBeVisible();
    await expect(page.getByText("步骤 1 / 3")).toBeVisible();
    await page.getByRole("button", { name: "下一步" }).click();

    await expect(page.getByText("步骤 2 / 3")).toBeVisible();
    await page.getByText("混合模式（按任务路由）").click();
    await page.getByRole("button", { name: "下一步" }).click();

    await expect(page.getByText("步骤 3 / 3")).toBeVisible();
    await page.getByRole("button", { name: "跳过模型配置，直接开始" }).click();

    await expect(page.getByText("欢迎使用 Manju Studio")).toBeHidden();
    await expect(page.locator("header").getByText("混合模式（按任务路由）")).toBeVisible();
  });

  test("2. Project creation and project switching", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");

    // Create a new project via top bar modal
    await page.locator("header").getByRole("button", { name: "新建项目" }).click();
    await expect(page.getByRole("heading", { name: "新建改编项目" })).toBeVisible();
    await page.getByPlaceholder("例如：青云问道·第一季").fill("剑气长城·新项目");
    await page.getByPlaceholder("例如：青云问道（完整版）").fill("剑气长城");
    await page.getByRole("button", { name: "创建项目" }).click();

    await expect(page.locator("header").getByText("剑气长城·新项目")).toBeVisible();

    // Navigate to project list and switch to another project
    await page.locator("aside").getByRole("button", { name: "项目管理" }).click();
    await expect(page.getByRole("heading", { name: "星海迷航·测试项目" })).toBeVisible();
    const targetCard = page
      .getByRole("heading", { name: "星海迷航·测试项目" })
      .locator("xpath=ancestor::div[contains(@class,'rounded-lg')][1]");
    await targetCard.getByRole("button", { name: "详情" }).click();

    await expect(page.locator("header").getByText("星海迷航·测试项目")).toBeVisible();
  });

  test("3. Novel import preview and commit flow", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");

    await page.locator("aside").getByRole("button", { name: "小说导入" }).click();
    await expect(page.getByText("小说导入与章节解析")).toBeVisible();

    await page.getByRole("button", { name: "选择小说文件" }).click();
    await expect(page.getByText("章节目录预览：青云问道_新校本.txt")).toBeVisible();
    await expect(page.getByText("共识别 2 章")).toBeVisible();

    await page.getByRole("button", { name: "确认目录并入库" }).click();
    await expect(page.getByText(/导入成功：《青云问道_新校本\.txt》/)).toBeVisible();
  });

  test("4. Chapter reader pagination and short-term search", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");

    await page.locator("aside").getByRole("button", { name: "章节阅读器" }).click();
    await expect(page.getByText("第一章 寒山拜师").first()).toBeVisible();
    await expect(page.getByText("暮雪纷飞，少年林渊背负残剑")).toBeVisible();

    await page.getByPlaceholder(/全文检索原著/).fill("林渊");
    await page.getByRole("button", { name: "全文搜索" }).click();
    await expect(page.getByText("搜索结果：共 1 条命中")).toBeVisible();
    await expect(page.getByText("短词 LIKE 回退")).toBeVisible();
  });

  test("5. Model settings page: connection test, error state, and task routing", async ({ page }) => {
    await installMockTauriIpc(page, { failModelTest: true });
    await page.goto("/");

    await page.locator("aside").getByRole("button", { name: "模型管理" }).click();
    await expect(page.getByText("AI 模型管理与任务路由")).toBeVisible();
    await expect(page.getByText("本地 Ollama Qwen2.5", { exact: true })).toBeVisible();

    // Test connection displays structured IPC error cleanly
    await page.getByRole("button", { name: "测试连接" }).click();
    await expect(page.getByText(/PROVIDER_UNREACHABLE/)).toBeVisible();

    // Add a new local LM Studio profile
    await page.getByRole("button", { name: "新增模型配置" }).click();
    await page.getByPlaceholder("例如：本地 Ollama Qwen2.5").fill("本地 LM Studio");
    await page.getByRole("button", { name: "保存配置" }).click();
    await expect(page.getByText("模型配置已保存")).toBeVisible();
    await expect(page.getByText("本地 LM Studio", { exact: true })).toBeVisible();
  });

  test("6. Story Bible approval workflow and evidence jump to reader", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");

    await page.locator("aside").getByRole("button", { name: "小说圣经" }).click();
    await expect(page.getByText("小说圣经（Story Bible）")).toBeVisible();
    await expect(page.getByText("林渊", { exact: true })).toBeVisible();

    // Approve character
    await page.locator('button[title="确认设定（防止被 AI 覆盖）"]').first().click();

    // Open evidence drawer and jump to original novel segment
    await page.getByRole("button", { name: "证据" }).first().click();
    await expect(page.getByText("原著证据追溯 · 人物：林渊")).toBeVisible();
    await expect(page.getByText("原文已核实")).toBeVisible();

    await page.getByRole("button", { name: "跳转原著段落" }).click();
    await expect(page.getByText("暮雪纷飞，少年林渊背负残剑")).toBeVisible();
  });

  test("7 & 8. Episode script editor, undo/redo, save, and multi-version diff", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");

    await page.locator("aside").getByRole("button", { name: "分集剧本" }).click();
    await expect(page.getByText("AI 分集剧本工作台")).toBeVisible();
    await expect(page.getByText("预计总时长：118 秒")).toBeVisible();
    await expect(page.getByText("时长合规 (60~180s)")).toBeVisible();

    // Compare two versions (v1 vs v2)
    await page.getByRole("button", { name: "对比最近两版" }).click();
    await expect(page.getByText(/版本对比：v1 → v2/)).toBeVisible();
    await expect(page.getByText(/场景 #2 · added/)).toBeVisible();

    // Approving a dirty draft must first save it and then approve the ID returned by save.
    const titleInput = page.locator("input").filter({ hasValue: /寒山暮雪立门前/ }).first();
    await titleInput.fill("第一集：寒山暮雪立门前（终审版）");
    await page.getByRole("button", { name: "保存并批准" }).click();
    await expect(page.getByText(/已批准剧本 v3/)).toBeVisible();
    await expect(titleInput).toHaveValue("第一集：寒山暮雪立门前（终审版）");
  });

  test("逐章分析在发送原著前确认实际模型和范围", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");
    await page.locator("aside").getByRole("button", { name: "小说分析" }).click();
    const start = page.getByRole("button", { name: "开始全书逐章分析" });
    const dismissed = page.waitForEvent("dialog").then(async (dialog) => {
      expect(dialog.message()).toContain("https://model.invalid");
      expect(dialog.message()).toContain("chapter-review");
      expect(dialog.message()).toContain("第 1 章《山门异变》");
      await dialog.dismiss();
    });
    await start.click();
    await dismissed;
    await expect(page.getByText("等待执行章节")).toHaveCount(0);
    const accepted = page.waitForEvent("dialog").then((dialog) => dialog.accept());
    await start.click();
    await accepted;
    await expect(page.getByText("逐章分析任务正在运行。")).toBeVisible();
  });

  test("9. Quality review run, severity filter, and manual issue status update", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");

    await page.locator("aside").getByRole("button", { name: "质量审核" }).click();
    await expect(page.getByText("AI 质量审核（12 维一致性检查）")).toBeVisible();

    await page.getByRole("button", { name: "执行本集质量审核" }).click();
    await expect(page.getByText(/质量审核完成/)).toBeVisible();
    await expect(page.getByText("场景 02 中玄清长老称谓与原著第一章略有偏差")).toBeVisible();

    await page.getByRole("button", { name: "已解决" }).click();
    await expect(page.getByText("resolved")).toBeVisible();
  });

  test("10. Export DOCX and consistent project backup & restore", async ({ page }) => {
    await installMockTauriIpc(page);
    await page.goto("/");

    await page.locator("aside").getByRole("button", { name: "导出与备份" }).click();
    await expect(page.getByText("导出中心与一致性备份恢复")).toBeVisible();

    await page.getByRole("button", { name: "立即导出" }).click();
    await expect(page.getByText(/已导出至 .*\.docx/)).toBeVisible();

    await page.getByRole("button", { name: "立即备份当前项目 (.zip)" }).click();
    await expect(page.getByText(/备份成功：.*backup_20261216\.zip/)).toBeVisible();

    await page.getByRole("button", { name: "从备份包恢复项目" }).click();
    await expect(page.getByText(/已成功恢复项目「青云问道·恢复副本」/)).toBeVisible();
  });
});
