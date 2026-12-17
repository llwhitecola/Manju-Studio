import { useEffect, useState } from "react";
import {
  CheckCircle2,
  Cpu,
  KeyRound,
  ListTree,
  Loader2,
  Pencil,
  PlugZap,
  Plus,
  RefreshCw,
  Shield,
  Star,
  Trash2,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import {
  AI_TASK_LABELS,
  PRIVACY_LABELS,
  PROVIDER_LABELS,
  type AiTaskType,
  type ModelInfo,
  type ModelProfileDetail,
  type PrivacyMode,
  type ProviderHealth,
  type ProviderType,
  type TaskRouteDto,
} from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

interface FormState {
  id: string | null;
  name: string;
  providerType: ProviderType;
  baseUrl: string;
  apiPath: string;
  modelName: string;
  apiKey: string;
  clearApiKey: boolean;
  hasExistingKey: boolean;
  contextLength: number;
  maxOutputTokens: number;
  temperature: number;
  timeoutSecs: number;
  maxConcurrency: number;
  isDefault: boolean;
  enabled: boolean;
}

const DEFAULT_FORM: FormState = {
  id: null,
  name: "",
  providerType: "ollama",
  baseUrl: "http://127.0.0.1:11434",
  apiPath: "",
  modelName: "qwen2.5:14b",
  apiKey: "",
  clearApiKey: false,
  hasExistingKey: false,
  contextLength: 16384,
  maxOutputTokens: 4096,
  temperature: 0.3,
  timeoutSecs: 120,
  maxConcurrency: 2,
  isDefault: false,
  enabled: true,
};

function defaultUrlForProvider(t: ProviderType): string {
  switch (t) {
    case "ollama":
      return "http://127.0.0.1:11434";
    case "lm_studio":
      return "http://127.0.0.1:1234";
    case "openai":
      return "https://api.openai.com";
    default:
      return "http://127.0.0.1:8000";
  }
}

export function ModelSettingsPage() {
  const bootstrap = useAppStore((s) => s.bootstrap);
  const updatePrivacyMode = useAppStore((s) => s.updatePrivacyMode);
  const initializeApp = useAppStore((s) => s.initializeApp);

  const [profiles, setProfiles] = useState<ModelProfileDetail[]>([]);
  const [routes, setRoutes] = useState<TaskRouteDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  const [modalOpen, setModalOpen] = useState(false);
  const [form, setForm] = useState<FormState>(DEFAULT_FORM);
  const [saving, setSaving] = useState(false);
  const [modalError, setModalError] = useState<string | null>(null);
  const [settingDefaultId, setSettingDefaultId] = useState<string | null>(null);

  const [testingId, setTestingId] = useState<string | null>(null);
  const [healthMap, setHealthMap] = useState<Record<string, ProviderHealth>>({});
  const [remoteModelsMap, setRemoteModelsMap] = useState<Record<string, ModelInfo[]>>({});
  const [fetchingModelsId, setFetchingModelsId] = useState<string | null>(null);

  const currentMode: PrivacyMode = bootstrap?.privacyMode ?? "local_only";

  async function loadAll() {
    setLoading(true);
    setLocalError(null);
    try {
      const [p, r] = await Promise.all([
        ipc.modelProfileListDetail(),
        ipc.taskRouteGetAll(),
      ]);
      setProfiles(p);
      setRoutes(r);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void loadAll();
  }, []);

  function openCreateModal() {
    setForm({ ...DEFAULT_FORM, isDefault: profiles.length === 0 });
    setModalOpen(true);
    setLocalError(null);
    setModalError(null);
  }

  function openEditModal(p: ModelProfileDetail) {
    setForm({
      id: p.id,
      name: p.name,
      providerType: p.providerType,
      baseUrl: p.baseUrl,
      apiPath: p.apiPath ?? "",
      modelName: p.modelName,
      apiKey: "",
      clearApiKey: false,
      hasExistingKey: p.hasApiKey,
      contextLength: p.contextLength,
      maxOutputTokens: p.maxOutputTokens,
      temperature: p.temperature,
      timeoutSecs: p.timeoutSecs,
      maxConcurrency: p.maxConcurrency,
      isDefault: p.isDefault,
      enabled: p.enabled,
    });
    setModalOpen(true);
    setLocalError(null);
    setModalError(null);
  }

  async function handleSaveForm(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    setLocalError(null);
    setModalError(null);
    setStatusNotice(null);
    try {
      await ipc.modelProfileUpsert({
        id: form.id,
        name: form.name.trim(),
        providerType: form.providerType,
        baseUrl: form.baseUrl.trim(),
        apiPath: form.apiPath.trim() || null,
        modelName: form.modelName.trim(),
        apiKey: form.apiKey.trim() || null,
        clearApiKey: form.clearApiKey,
        contextLength: Number(form.contextLength),
        maxOutputTokens: Number(form.maxOutputTokens),
        temperature: Number(form.temperature),
        timeoutSecs: Number(form.timeoutSecs),
        maxConcurrency: Number(form.maxConcurrency),
        isDefault: form.isDefault,
        enabled: form.isDefault ? true : form.enabled,
      });
      setModalOpen(false);
      setStatusNotice("模型配置已保存（API Key 已由 Windows DPAPI 加密存储）");
      await loadAll();
      await initializeApp();
    } catch (err) {
      const msg = err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err);
      setModalError(msg);
      setLocalError(msg);
    } finally {
      setSaving(false);
    }
  }

  async function handleSetDefault(p: ModelProfileDetail) {
    setSettingDefaultId(p.id);
    setLocalError(null);
    setStatusNotice(null);
    try {
      await ipc.modelProfileUpsert({
        id: p.id,
        name: p.name,
        providerType: p.providerType,
        baseUrl: p.baseUrl,
        apiPath: p.apiPath,
        modelName: p.modelName,
        apiKey: null,
        clearApiKey: false,
        contextLength: p.contextLength,
        maxOutputTokens: p.maxOutputTokens,
        temperature: p.temperature,
        timeoutSecs: p.timeoutSecs,
        maxConcurrency: p.maxConcurrency,
        isDefault: true,
        enabled: true,
      });
      setStatusNotice(`已将「${p.name}」设为默认模型`);
      await loadAll();
      await initializeApp();
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setSettingDefaultId(null);
    }
  }

  async function handleDelete(id: string) {
    setLocalError(null);
    setStatusNotice(null);
    try {
      await ipc.modelProfileDelete(id);
      setStatusNotice("已删除模型配置并清理对应 DPAPI 密文");
      await loadAll();
      await initializeApp();
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleTest(id: string) {
    setTestingId(id);
    setLocalError(null);
    try {
      const h = await ipc.modelProfileTest(id);
      setHealthMap((prev) => ({ ...prev, [id]: h }));
    } catch (err) {
      const msg = err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err);
      setHealthMap((prev) => ({
        ...prev,
        [id]: { ok: false, latencyMs: 0, message: msg, modelsCount: null },
      }));
    } finally {
      setTestingId(null);
    }
  }

  async function handleFetchModels(id: string) {
    setFetchingModelsId(id);
    setLocalError(null);
    try {
      const list = await ipc.modelProfileListRemoteModels(id);
      setRemoteModelsMap((prev) => ({ ...prev, [id]: list }));
      setStatusNotice(`成功获取 ${list.length} 个远程/本地可用模型`);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setFetchingModelsId(null);
    }
  }

  async function handleSelectDiscoveredModel(p: ModelProfileDetail, modelId: string) {
    try {
      await ipc.modelProfileUpsert({
        id: p.id,
        name: p.name,
        providerType: p.providerType,
        baseUrl: p.baseUrl,
        apiPath: p.apiPath,
        modelName: modelId,
        apiKey: null,
        clearApiKey: false,
        contextLength: p.contextLength,
        maxOutputTokens: p.maxOutputTokens,
        temperature: p.temperature,
        timeoutSecs: p.timeoutSecs,
        maxConcurrency: p.maxConcurrency,
        isDefault: p.isDefault,
        enabled: p.enabled,
      });
      setStatusNotice(`已将「${p.name}」的模型切换为 ${modelId}`);
      await loadAll();
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleRouteChange(taskType: AiTaskType, profileId: string) {
    setLocalError(null);
    try {
      const updated = await ipc.taskRouteUpdate(taskType, profileId || null);
      setRoutes(updated);
      setStatusNotice(`已更新任务「${AI_TASK_LABELS[taskType].label}」的模型路由`);
    } catch (err) {
      setLocalError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  const defaultProfile = profiles.find((p) => p.isDefault && p.enabled) ?? null;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">AI 模型管理与任务路由</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            支持 Ollama、LM Studio、OpenAI 兼容接口；API Key 经 Rust Windows DPAPI 加密保存，前端永不读取明文
          </p>
        </div>
        <Button onClick={openCreateModal}>
          <Plus className="h-4 w-4" />
          新增模型配置
        </Button>
      </div>

      {localError && (
        <div className="rounded-md border border-destructive/40 bg-destructive/15 px-4 py-3 text-xs text-red-200">
          {localError}
        </div>
      )}

      {statusNotice && (
        <div className="flex items-center gap-2 rounded-md border border-emerald-500/40 bg-emerald-500/15 px-4 py-2.5 text-xs text-emerald-200">
          <CheckCircle2 className="h-4 w-4 shrink-0" />
          <span>{statusNotice}</span>
        </div>
      )}

      {defaultProfile && !defaultProfile.isLocal && currentMode === "local_only" && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-200">
          <span>
            当前默认模型「{defaultProfile.name}」为云端/远程模型，但全局隐私模式为「仅本地」，调用时会被隐私策略拦截。
          </span>
          <Button
            size="sm"
            variant="outline"
            onClick={() => void updatePrivacyMode("hybrid")}
          >
            切换为混合模式
          </Button>
        </div>
      )}

      {/* Privacy Mode */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <Shield className="h-4 w-4 text-primary" />
            全局隐私控制模式（app.db 持久化）
          </CardTitle>
          <CardDescription>
            纯本地模式严格限制 loopback 回环地址且禁用 HTTP 重定向，禁止静默云回退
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
                className={`rounded-lg border p-3.5 text-left transition-colors ${
                  active
                    ? "border-primary bg-primary/10"
                    : "border-border bg-background/40 hover:bg-accent/50"
                }`}
              >
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold">{PRIVACY_LABELS[mode]}</span>
                  {active && <Badge variant="default">当前</Badge>}
                </div>
                <p className="mt-1.5 text-[11px] text-muted-foreground">
                  {mode === "local_only" && "仅放行 127.0.0.1 / localhost，绝不外发小说正文。"}
                  {mode === "hybrid" && "按 10 类任务路由表精确调度，失败不静默切换。"}
                  {mode === "cloud_first" && "优先使用已授权高能力云端模型，支持按任务覆盖。"}
                </p>
              </button>
            );
          })}
        </CardContent>
      </Card>

      {/* Model Profiles */}
      <Card>
        <CardHeader className="flex flex-row items-center justify-between">
          <div>
            <CardTitle className="flex items-center gap-2 text-sm">
              <Cpu className="h-4 w-4 text-primary" />
              模型配置列表（共 {profiles.length} 个）
            </CardTitle>
            <CardDescription>支持测试连接、拉取模型列表与独立并发/温度/上下文参数</CardDescription>
          </div>
          <Button size="sm" variant="outline" onClick={() => void loadAll()} disabled={loading}>
            <RefreshCw className="h-3.5 w-3.5" />
            刷新
          </Button>
        </CardHeader>
        <CardContent>
          {profiles.length === 0 ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              尚未配置任何模型。点击右上角“新增模型配置”接入本地 Ollama / LM Studio 或云端 OpenAI 兼容服务。
            </div>
          ) : (
            <div className="space-y-3">
              {profiles.map((p) => {
                const health = healthMap[p.id];
                const discovered = remoteModelsMap[p.id];
                return (
                  <div
                    key={p.id}
                    className="rounded-lg border border-border bg-background/40 p-4 space-y-2.5"
                  >
                    <div className="flex flex-wrap items-start justify-between gap-3">
                      <div className="space-y-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-semibold text-sm">{p.name}</span>
                          <Badge variant="outline">{PROVIDER_LABELS[p.providerType]}</Badge>
                          <Badge variant={p.isLocal ? "success" : "warning"}>
                            {p.isLocal ? "本地回环" : "远程/云端"}
                          </Badge>
                          {p.isDefault && <Badge variant="default">默认模型</Badge>}
                          {!p.enabled && <Badge variant="secondary">已停用</Badge>}
                          {p.hasApiKey && (
                            <Badge variant="outline" className="gap-1">
                              <KeyRound className="h-3 w-3" />
                              DPAPI 已加密
                            </Badge>
                          )}
                        </div>
                        <p className="font-mono text-xs text-muted-foreground">
                          模型：{p.modelName} · 地址：{p.baseUrl}
                          {p.apiPath ? p.apiPath : ""} · 上下文 {p.contextLength} / 输出{" "}
                          {p.maxOutputTokens} · 温度 {p.temperature} · 并发 {p.maxConcurrency}
                        </p>
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5">
                        {!p.isDefault && (
                          <Button
                            size="sm"
                            variant="outline"
                            disabled={settingDefaultId === p.id}
                            onClick={() => void handleSetDefault(p)}
                          >
                            {settingDefaultId === p.id ? (
                              <Loader2 className="h-3.5 w-3.5 animate-spin" />
                            ) : (
                              <Star className="h-3.5 w-3.5" />
                            )}
                            设为默认
                          </Button>
                        )}
                        <Button
                          size="sm"
                          variant="secondary"
                          disabled={testingId === p.id}
                          onClick={() => void handleTest(p.id)}
                        >
                          {testingId === p.id ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <PlugZap className="h-3.5 w-3.5" />
                          )}
                          测试连接
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={fetchingModelsId === p.id}
                          onClick={() => void handleFetchModels(p.id)}
                        >
                          {fetchingModelsId === p.id ? (
                            <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          ) : (
                            <RefreshCw className="h-3.5 w-3.5" />
                          )}
                          拉取模型
                        </Button>
                        <Button size="sm" variant="outline" onClick={() => openEditModal(p)}>
                          <Pencil className="h-3.5 w-3.5" />
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => void handleDelete(p.id)}
                          title="删除模型配置"
                        >
                          <Trash2 className="h-3.5 w-3.5 text-red-400" />
                        </Button>
                      </div>
                    </div>

                    {health && (
                      <div
                        className={`rounded px-3 py-1.5 text-xs ${
                          health.ok
                            ? "border border-emerald-500/30 bg-emerald-500/10 text-emerald-200"
                            : "border border-destructive/40 bg-destructive/15 text-red-200"
                        }`}
                      >
                        {health.ok
                          ? `✅ ${health.message}（延迟 ${health.latencyMs} ms）`
                          : `❌ ${health.message}`}
                      </div>
                    )}

                    {discovered && discovered.length > 0 && (
                      <div className="flex flex-wrap items-center gap-1.5 pt-1 text-xs">
                        <span className="text-muted-foreground">点击切换已发现模型：</span>
                        {discovered.slice(0, 12).map((m) => (
                          <button
                            key={m.id}
                            type="button"
                            onClick={() => void handleSelectDiscoveredModel(p, m.id)}
                            className={`rounded border px-2 py-0.5 font-mono text-[11px] transition-colors ${
                              m.id === p.modelName
                                ? "border-primary bg-primary/15 text-primary"
                                : "border-border hover:bg-accent"
                            }`}
                          >
                            {m.displayName}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </CardContent>
      </Card>

      {/* 10-Task Model Routing Table */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <ListTree className="h-4 w-4 text-primary" />
            10 类 AI 任务模型路由表（app.db / task_routes）
          </CardTitle>
          <CardDescription>
            未指定专属模型的任务将自动使用默认模型；失败时严禁静默切换至其他云服务
          </CardDescription>
        </CardHeader>
        <CardContent>
          <div className="divide-y divide-border">
            {routes.map((r) => {
              const meta = AI_TASK_LABELS[r.taskType];
              return (
                <div
                  key={r.taskType}
                  className="flex flex-wrap items-center justify-between gap-3 py-2.5 text-xs"
                >
                  <div>
                    <div className="font-medium">
                      {meta.label}{" "}
                      <span className="font-mono text-[11px] text-muted-foreground">
                        ({r.taskType})
                      </span>
                    </div>
                    <div className="text-[11px] text-muted-foreground">{meta.hint}</div>
                  </div>
                  <select
                    value={r.modelProfileId ?? ""}
                    onChange={(e) => void handleRouteChange(r.taskType, e.target.value)}
                    className="h-8 min-w-[240px] rounded-md border border-input bg-background px-2.5 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  >
                    <option value="">
                      {defaultProfile
                        ? `（跟随默认模型：${defaultProfile.name} ${defaultProfile.isLocal ? "[本地]" : "[远程]"}）`
                        : "（跟随默认模型）"}
                    </option>
                    {profiles
                      .filter((p) => p.enabled)
                      .map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.name} ({p.modelName}) {p.isLocal ? "[本地]" : "[远程]"}
                        </option>
                      ))}
                  </select>
                </div>
              );
            })}
          </div>
        </CardContent>
      </Card>

      {/* Add / Edit Modal */}
      {modalOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
          <div className="w-full max-w-xl rounded-lg border border-border bg-card shadow-2xl max-h-[90vh] overflow-y-auto">
            <div className="flex items-center justify-between border-b border-border px-5 py-3.5">
              <h2 className="text-base font-semibold">
                {form.id ? "编辑模型配置" : "新增模型配置"}
              </h2>
              <Button variant="ghost" size="icon" onClick={() => setModalOpen(false)}>
                <X className="h-4 w-4" />
              </Button>
            </div>

            <form onSubmit={handleSaveForm} className="space-y-4 p-5 text-xs">
              {modalError && (
                <div className="rounded-md border border-destructive/40 bg-destructive/15 px-3 py-2 text-xs text-red-200">
                  {modalError}
                </div>
              )}
              <div className="grid gap-3 md:grid-cols-2">
                <div className="space-y-1">
                  <label className="font-medium">配置名称 *</label>
                  <Input
                    value={form.name}
                    onChange={(e) => setForm({ ...form, name: e.target.value })}
                    placeholder="例如：本地 Ollama Qwen2.5"
                    required
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">Provider 类型 *</label>
                  <select
                    value={form.providerType}
                    onChange={(e) => {
                      const pt = e.target.value as ProviderType;
                      setForm({
                        ...form,
                        providerType: pt,
                        baseUrl: form.id ? form.baseUrl : defaultUrlForProvider(pt),
                      });
                    }}
                    className="flex h-9 w-full rounded-md border border-input bg-background px-3 py-1 text-xs text-foreground"
                  >
                    {(["ollama", "lm_studio", "openai_compatible", "openai"] as ProviderType[]).map(
                      (pt) => (
                        <option key={pt} value={pt}>
                          {PROVIDER_LABELS[pt]}
                        </option>
                      )
                    )}
                  </select>
                </div>
              </div>

              <div className="grid gap-3 md:grid-cols-3">
                <div className="space-y-1 md:col-span-2">
                  <label className="font-medium">服务地址 (Base URL) *</label>
                  <Input
                    value={form.baseUrl}
                    onChange={(e) => setForm({ ...form, baseUrl: e.target.value })}
                    placeholder="http://127.0.0.1:11434"
                    className="font-mono"
                    required
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">自定义 API 路径（可选）</label>
                  <Input
                    value={form.apiPath}
                    onChange={(e) => setForm({ ...form, apiPath: e.target.value })}
                    placeholder="/v1/chat/completions"
                    className="font-mono"
                  />
                </div>
              </div>

              <div className="grid gap-3 md:grid-cols-2">
                <div className="space-y-1">
                  <label className="font-medium">模型名称 *</label>
                  <Input
                    value={form.modelName}
                    onChange={(e) => setForm({ ...form, modelName: e.target.value })}
                    placeholder="qwen2.5:14b / gpt-4o"
                    className="font-mono"
                    required
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">
                    API Key（只写 · Windows DPAPI 加密）
                  </label>
                  <Input
                    type="password"
                    value={form.apiKey}
                    onChange={(e) => setForm({ ...form, apiKey: e.target.value })}
                    placeholder={
                      form.hasExistingKey ? "已加密保存，留空表示不修改" : "本地模型可留空"
                    }
                  />
                  {form.hasExistingKey && (
                    <label className="flex items-center gap-1.5 pt-1 text-[11px] text-muted-foreground">
                      <input
                        type="checkbox"
                        checked={form.clearApiKey}
                        onChange={(e) => setForm({ ...form, clearApiKey: e.target.checked })}
                      />
                      清除已保存密钥
                    </label>
                  )}
                </div>
              </div>

              <div className="grid gap-3 md:grid-cols-3">
                <div className="space-y-1">
                  <label className="font-medium">上下文长度</label>
                  <Input
                    type="number"
                    min={512}
                    value={form.contextLength}
                    onChange={(e) => setForm({ ...form, contextLength: Number(e.target.value) })}
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">最大输出 Token</label>
                  <Input
                    type="number"
                    min={64}
                    value={form.maxOutputTokens}
                    onChange={(e) => setForm({ ...form, maxOutputTokens: Number(e.target.value) })}
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">温度 (0.0～2.0)</label>
                  <Input
                    type="number"
                    step="0.1"
                    min={0}
                    max={2}
                    value={form.temperature}
                    onChange={(e) => setForm({ ...form, temperature: Number(e.target.value) })}
                  />
                </div>
              </div>

              <div className="grid gap-3 md:grid-cols-2">
                <div className="space-y-1">
                  <label className="font-medium">请求超时（秒）</label>
                  <Input
                    type="number"
                    min={5}
                    max={1800}
                    value={form.timeoutSecs}
                    onChange={(e) => setForm({ ...form, timeoutSecs: Number(e.target.value) })}
                  />
                </div>
                <div className="space-y-1">
                  <label className="font-medium">最大并发数（1～32）</label>
                  <Input
                    type="number"
                    min={1}
                    max={32}
                    value={form.maxConcurrency}
                    onChange={(e) => setForm({ ...form, maxConcurrency: Number(e.target.value) })}
                  />
                </div>
              </div>

              <div className="flex items-center gap-6 pt-1">
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={form.isDefault}
                    onChange={(e) =>
                      setForm({
                        ...form,
                        isDefault: e.target.checked,
                        enabled: e.target.checked ? true : form.enabled,
                      })
                    }
                    className="accent-primary"
                  />
                  设为默认模型
                </label>
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={form.enabled}
                    onChange={(e) =>
                      setForm({
                        ...form,
                        enabled: e.target.checked,
                        isDefault: e.target.checked ? form.isDefault : false,
                      })
                    }
                    className="accent-primary"
                  />
                  启用该配置
                </label>
              </div>

              <div className="flex justify-end gap-2 pt-2">
                <Button type="button" variant="outline" onClick={() => setModalOpen(false)}>
                  取消
                </Button>
                <Button type="submit" disabled={saving}>
                  {saving ? "保存中..." : "保存配置"}
                </Button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
