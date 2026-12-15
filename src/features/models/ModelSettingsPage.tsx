import { Cpu, Shield } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { PRIVACY_LABELS, type PrivacyMode } from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

export function ModelSettingsPage() {
  const bootstrap = useAppStore((s) => s.bootstrap);
  const models = useAppStore((s) => s.models);
  const updatePrivacyMode = useAppStore((s) => s.updatePrivacyMode);

  const currentMode: PrivacyMode = bootstrap?.privacyMode ?? "local_only";

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-xl font-semibold tracking-tight">AI 模型与隐私策略</h1>
        <p className="mt-1 text-xs text-muted-foreground">
          全局策略存储于 app.db；API Key 仅通过 Rust Windows DPAPI 加密保存，前端永不接触明文密钥
        </p>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Shield className="h-4 w-4 text-primary" />
            全局隐私控制模式（已接入 app.db 持久化）
          </CardTitle>
          <CardDescription>
            纯本地模式下仅允许 loopback 本地服务，严禁向任何云端外发小说正文
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-3">
          {(["local_only", "hybrid", "cloud_first"] as PrivacyMode[]).map((mode) => {
            const active = currentMode === mode;
            return (
              <button
                key={mode}
                type="button"
                onClick={() => void updatePrivacyMode(mode)}
                className={`rounded-lg border p-4 text-left transition-colors ${
                  active
                    ? "border-primary bg-primary/10"
                    : "border-border bg-background/40 hover:bg-accent/50"
                }`}
              >
                <div className="flex items-center justify-between">
                  <span className="text-sm font-medium">{PRIVACY_LABELS[mode]}</span>
                  {active && <Badge variant="default">当前</Badge>}
                </div>
                <p className="mt-2 text-xs text-muted-foreground">
                  {mode === "local_only" && "只允许 Ollama / LM Studio 等本地回环地址，绝不静默转云端。"}
                  {mode === "hybrid" && "按任务路由选择本地或云端模型，云端调用前明确提示发送范围。"}
                  {mode === "cloud_first" && "优先使用已授权的高能力云端模型，失败时不静默切换至其他云。"}
                </p>
              </button>
            );
          })}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Cpu className="h-4 w-4 text-primary" />
            已配置模型列表（app.db / model_profiles）
          </CardTitle>
          <CardDescription>
            Stage 1 已就绪数据库表结构与只读列表接口；Provider 连接测试、模型拉取与 DPAPI 密钥录入将在 Stage 3 实现
          </CardDescription>
        </CardHeader>
        <CardContent>
          {models.length === 0 ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              当前尚未配置任何 AI 模型。无模型时您仍可完整使用项目管理与本地资料工作流。
            </div>
          ) : (
            <div className="divide-y divide-border">
              {models.map((m) => (
                <div key={m.id} className="flex items-center justify-between py-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="font-medium">{m.name}</span>
                      <Badge variant="outline">{m.providerType}</Badge>
                      {m.isLocal && <Badge variant="success">本地</Badge>}
                    </div>
                    <p className="mt-0.5 font-mono text-xs text-muted-foreground">
                      {m.modelName} · {m.baseUrl}
                    </p>
                  </div>
                  <Badge variant={m.enabled ? "default" : "secondary"}>
                    {m.enabled ? "已启用" : "已停用"}
                  </Badge>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
