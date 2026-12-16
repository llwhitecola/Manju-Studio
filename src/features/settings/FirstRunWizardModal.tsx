import { useState } from "react";
import { CheckCircle2, Cpu, FolderKanban, Shield, Sparkles } from "lucide-react";
import { Button } from "@/components/ui/button";
import { ipc } from "@/lib/ipc/client";
import { PRIVACY_LABELS, type PrivacyMode } from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

interface FirstRunWizardModalProps {
  open: boolean;
  onClose: () => void;
}

export function FirstRunWizardModal({ open, onClose }: FirstRunWizardModalProps) {
  const bootstrap = useAppStore((s) => s.bootstrap);
  const updatePrivacyMode = useAppStore((s) => s.updatePrivacyMode);
  const initializeApp = useAppStore((s) => s.initializeApp);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [selectedMode, setSelectedMode] = useState<PrivacyMode>(
    bootstrap?.privacyMode ?? "local_only"
  );
  const [finishing, setFinishing] = useState(false);
  const [wizardError, setWizardError] = useState<string | null>(null);

  if (!open) return null;

  async function handleFinish(goToModels: boolean) {
    setFinishing(true);
    setWizardError(null);
    try {
      await updatePrivacyMode(selectedMode);
      await ipc.appSetOnboardingCompleted(true);
      await initializeApp();
      onClose();
      if (goToModels) {
        setActivePage("models");
      }
    } catch (err) {
      setWizardError(err instanceof Error ? err.message : String(err));
    } finally {
      setFinishing(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
      <div className="w-full max-w-xl rounded-lg border border-border bg-card shadow-2xl">
        <div className="border-b border-border px-6 py-4">
          <div className="flex items-center gap-2 text-base font-semibold">
            <Sparkles className="h-4 w-4 text-primary" />
            欢迎使用 Manju Studio V{bootstrap?.appVersion ?? "1.0.0"}
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            步骤 {step} / 3 · Windows 本地优先 AI 小说改编与漫剧剧本工作站
          </p>
        </div>

        <div className="p-6 text-xs space-y-4">
          {wizardError && (
            <div className="rounded-md border border-destructive/40 bg-destructive/15 px-3 py-2 text-xs text-red-200">
              {wizardError}
            </div>
          )}
          {step === 1 && (
            <div className="space-y-3">
              <div className="flex items-center gap-2 text-sm font-semibold">
                <FolderKanban className="h-4 w-4 text-primary" />
                本地独立数据目录与双库隔离
              </div>
              <p className="text-muted-foreground leading-relaxed">
                Manju Studio 所有项目均保存在本地磁盘，不依赖云端账号。每个小说项目拥有独立的{" "}
                <code className="font-mono text-foreground">project.db</code> 与 8 个标准子目录，支持独立迁移与一致性备份。
              </p>
              <div className="rounded border border-border bg-background/60 p-3 font-mono text-[11px] space-y-1">
                <div>数据根目录：{bootstrap?.dataRoot ?? "D:\\ManjuStudio"}</div>
                <div>应用数据库：{bootstrap?.appDbPath ?? "Config\\app.db"}</div>
                <div>滚动日志：{bootstrap?.logsDir ?? "Logs\\"}</div>
              </div>
              <p className="text-[11px] text-muted-foreground">
                提示：如需自定义数据根目录，可通过环境变量 <code className="font-mono">MANJU_DATA_ROOT</code> 指定。
              </p>
            </div>
          )}

          {step === 2 && (
            <div className="space-y-3">
              <div className="flex items-center gap-2 text-sm font-semibold">
                <Shield className="h-4 w-4 text-primary" />
                选择数据隐私模式
              </div>
              <div className="space-y-2">
                {(["local_only", "hybrid", "cloud_first"] as PrivacyMode[]).map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() => setSelectedMode(m)}
                    className={`w-full rounded-md border p-3 text-left transition-colors ${
                      selectedMode === m
                        ? "border-primary bg-primary/10"
                        : "border-border hover:bg-accent/50"
                    }`}
                  >
                    <div className="font-medium">{PRIVACY_LABELS[m]}</div>
                    <div className="mt-0.5 text-[11px] text-muted-foreground">
                      {m === "local_only" &&
                        "推荐注重版权保密的创作者：仅允许本地 loopback 模型（如 Ollama / LM Studio），绝不外发小说正文。"}
                      {m === "hybrid" &&
                        "章节提取走本地模型，全书分析/改编/剧本按任务路由调用云端高能力模型。"}
                      {m === "cloud_first" && "优先使用已授权的云端 OpenAI 兼容模型。"}
                    </div>
                  </button>
                ))}
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="space-y-3">
              <div className="flex items-center gap-2 text-sm font-semibold">
                <Cpu className="h-4 w-4 text-primary" />
                AI 模型与无模型离线就绪
              </div>
              <p className="text-muted-foreground leading-relaxed">
                即使暂不配置任何 AI 模型或处于完全离线环境，您依然可以完整使用项目管理、TXT/EPUB/DOCX 小说导入、章节编辑、FTS5 全文检索、小说圣经手动整理、剧本编辑与 DOCX 导出。
              </p>
              <div className="flex items-center gap-2 rounded border border-emerald-500/30 bg-emerald-500/10 p-3 text-emerald-200">
                <CheckCircle2 className="h-4 w-4 shrink-0" />
                <span>API Key 采用 Windows DPAPI 加密存储，永不以明文写入数据库或项目备份包。</span>
              </div>
            </div>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-border px-6 py-3.5">
          <div>
            {step > 1 && (
              <Button
                size="sm"
                variant="outline"
                onClick={() => setStep((s) => (s === 3 ? 2 : 1))}
              >
                上一步
              </Button>
            )}
          </div>
          <div className="flex items-center gap-2">
            {step < 3 ? (
              <Button size="sm" onClick={() => setStep((s) => (s === 1 ? 2 : 3))}>
                下一步
              </Button>
            ) : (
              <>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={finishing}
                  onClick={() => void handleFinish(false)}
                >
                  跳过模型配置，直接开始
                </Button>
                <Button
                  size="sm"
                  disabled={finishing}
                  onClick={() => void handleFinish(true)}
                >
                  完成并前往配置模型
                </Button>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
