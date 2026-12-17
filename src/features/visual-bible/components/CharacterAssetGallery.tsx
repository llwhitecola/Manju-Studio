import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { AlertCircle, ImagePlus, Lock, Trash2, Unlock, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ipc, IpcError } from "@/lib/ipc/client";
import type { CharacterVisualAssetDto, CharacterVisualLookDto } from "@/lib/ipc/types";
import { ASSET_TYPE_OPTIONS, labelForAssetType } from "@/features/visual-bible/constants";

interface Props {
  projectId: string;
  characterId: string;
  looks: CharacterVisualLookDto[];
  assets: CharacterVisualAssetDto[];
  onRefresh: () => Promise<void>;
  onError: (msg: string) => void;
  onNotice: (msg: string) => void;
}

export function CharacterAssetGallery({
  projectId,
  characterId,
  looks,
  assets,
  onRefresh,
  onError,
  onNotice,
}: Props) {
  const [importAssetType, setImportAssetType] = useState("portrait");
  const [importLookId, setImportLookId] = useState("");
  const [importDesc, setImportDesc] = useState("");
  const [filterLookId, setFilterLookId] = useState("all");
  const [busy, setBusy] = useState(false);
  const [previews, setPreviews] = useState<Record<string, string>>({});
  const [previewErrors, setPreviewErrors] = useState<Record<string, boolean>>({});
  const [lightboxAsset, setLightboxAsset] = useState<CharacterVisualAssetDto | null>(null);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);

  useEffect(() => {
    let disposed = false;
    async function loadThumbs() {
      for (const a of assets) {
        if (disposed || previews[a.id] || previewErrors[a.id]) continue;
        if (!a.fileExists) {
          setPreviewErrors((prev) => ({ ...prev, [a.id]: true }));
          continue;
        }
        try {
          const url = await ipc.visualAssetReadDataUrl(projectId, a.id);
          if (!disposed) {
            setPreviews((prev) => ({ ...prev, [a.id]: url }));
          }
        } catch {
          if (!disposed) {
            setPreviewErrors((prev) => ({ ...prev, [a.id]: true }));
          }
        }
      }
    }
    void loadThumbs();
    return () => {
      disposed = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [assets, projectId]);

  async function handleImportImages() {
    setBusy(true);
    try {
      const selected = await open({
        multiple: true,
        title: "选择人物参考图片（PNG / JPG / WEBP / BMP）",
        filters: [{ name: "图片文件", extensions: ["png", "jpg", "jpeg", "webp", "bmp"] }],
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      let importedCount = 0;
      for (const filePath of paths) {
        await ipc.visualAssetImport({
          projectId,
          characterId,
          lookId: importLookId || null,
          sourceFilePath: filePath,
          assetType: importAssetType,
          description: importDesc,
          tags: [],
        });
        importedCount += 1;
      }
      setImportDesc("");
      onNotice(`已成功导入 ${importedCount} 张参考图片并复制到项目本地目录`);
      await onRefresh();
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleUpdateAsset(
    assetId: string,
    patch: { assetType?: string; lookId?: string | null; clearLookId?: boolean; isLocked?: boolean }
  ) {
    setBusy(true);
    try {
      await ipc.visualAssetUpdate({
        projectId,
        assetId,
        ...patch,
      });
      await onRefresh();
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleDeleteAsset(assetId: string) {
    setBusy(true);
    try {
      await ipc.visualAssetDelete(projectId, assetId);
      setConfirmDeleteId(null);
      if (lightboxAsset?.id === assetId) setLightboxAsset(null);
      onNotice("已删除参考图片及项目内副本");
      await onRefresh();
    } catch (err) {
      onError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusy(false);
    }
  }

  const filteredAssets =
    filterLookId === "all"
      ? assets
      : filterLookId === "unassigned"
        ? assets.filter((a) => !a.lookId)
        : assets.filter((a) => a.lookId === filterLookId);

  return (
    <div className="space-y-4">
      {/* Import Toolbar */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">导入本地人物参考图片（不自动上传云端）</CardTitle>
          <CardDescription>
            支持 PNG / JPG / WEBP / BMP；导入后自动校验真实图片格式、解析尺寸与 SHA-256 并复制到项目目录
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-wrap items-end gap-2.5 text-xs">
          <div>
            <label className="text-muted-foreground">图片分类</label>
            <select
              value={importAssetType}
              onChange={(e) => setImportAssetType(e.target.value)}
              className="mt-1 flex h-9 rounded-md border border-input bg-background px-2.5 text-xs"
            >
              {ASSET_TYPE_OPTIONS.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="text-muted-foreground">关联造型（可选）</label>
            <select
              value={importLookId}
              onChange={(e) => setImportLookId(e.target.value)}
              className="mt-1 flex h-9 rounded-md border border-input bg-background px-2.5 text-xs"
            >
              <option value="">（通用人物参考，不绑定特定造型）</option>
              {looks.map((l) => (
                <option key={l.id} value={l.id}>
                  {l.lookName}
                </option>
              ))}
            </select>
          </div>
          <div className="flex-1 min-w-[160px]">
            <label className="text-muted-foreground">备注说明</label>
            <Input
              value={importDesc}
              onChange={(e) => setImportDesc(e.target.value)}
              placeholder="例如：正面三视图 / 愤怒表情参考"
              className="mt-1"
            />
          </div>
          <Button size="sm" disabled={busy} onClick={() => void handleImportImages()}>
            <ImagePlus className="h-3.5 w-3.5" />
            选择本地图片导入
          </Button>
        </CardContent>
      </Card>

      {/* Filter Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <span className="text-muted-foreground">
          共 {assets.length} 张参考图片（当前显示 {filteredAssets.length} 张）
        </span>
        <select
          value={filterLookId}
          onChange={(e) => setFilterLookId(e.target.value)}
          className="h-8 rounded-md border border-input bg-background px-2.5 text-xs"
        >
          <option value="all">全部参考图片</option>
          <option value="unassigned">仅通用人物参考</option>
          {looks.map((l) => (
            <option key={l.id} value={l.id}>
              仅造型：{l.lookName}
            </option>
          ))}
        </select>
      </div>

      {/* Gallery Grid */}
      {filteredAssets.length === 0 ? (
        <div className="rounded-md border border-dashed border-border py-12 text-center text-xs text-muted-foreground">
          暂无参考图片。可点击上方「选择本地图片导入」添加人物头像、三视图、表情图或服装参考图。
        </div>
      ) : (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {filteredAssets.map((a) => {
            const thumb = previews[a.id];
            const loadFailed = previewErrors[a.id] || !a.fileExists;
            const lookName = looks.find((l) => l.id === a.lookId)?.lookName;
            return (
              <Card key={a.id} className="overflow-hidden">
                <div
                  onClick={() => !loadFailed && setLightboxAsset(a)}
                  className="relative flex h-44 cursor-pointer items-center justify-center bg-black/40"
                >
                  {loadFailed ? (
                    <div className="flex flex-col items-center gap-1 text-xs text-red-300 px-3 text-center">
                      <AlertCircle className="h-5 w-5" />
                      <span>图片文件缺失或无法预览</span>
                    </div>
                  ) : thumb ? (
                    <img
                      src={thumb}
                      alt={a.fileName}
                      className="h-full w-full object-contain"
                    />
                  ) : (
                    <span className="text-xs text-muted-foreground">加载缩略图...</span>
                  )}
                  <div className="absolute left-2 top-2 flex flex-wrap gap-1">
                    <Badge variant="default" className="text-[10px]">
                      {labelForAssetType(a.assetType)}
                    </Badge>
                    {a.isDuplicateHash && (
                      <Badge variant="warning" className="text-[10px]">
                        重复文件
                      </Badge>
                    )}
                    {a.isLocked && (
                      <Badge variant="secondary" className="text-[10px]">
                        已锁定
                      </Badge>
                    )}
                  </div>
                </div>
                <CardContent className="p-3 space-y-2 text-xs">
                  <div className="truncate font-medium" title={a.fileName}>
                    {a.fileName}
                  </div>
                  <div className="font-mono text-[11px] text-muted-foreground">
                    {a.width}×{a.height} · {(a.fileSize / 1024).toFixed(1)} KB ·{" "}
                    {a.sha256.slice(0, 8)}
                  </div>
                  {lookName && (
                    <div className="text-[11px] text-primary">关联造型：{lookName}</div>
                  )}
                  {a.description && (
                    <div className="text-[11px] text-muted-foreground">{a.description}</div>
                  )}

                  <div className="grid grid-cols-2 gap-1.5 pt-1">
                    <select
                      disabled={busy || a.isLocked}
                      value={a.assetType}
                      onChange={(e) => void handleUpdateAsset(a.id, { assetType: e.target.value })}
                      className="h-7 rounded border border-input bg-background px-1.5 text-[11px]"
                    >
                      {ASSET_TYPE_OPTIONS.map((o) => (
                        <option key={o.value} value={o.value}>
                          {o.label}
                        </option>
                      ))}
                    </select>
                    <select
                      disabled={busy || a.isLocked}
                      value={a.lookId ?? ""}
                      onChange={(e) =>
                        void handleUpdateAsset(a.id, {
                          lookId: e.target.value || null,
                          clearLookId: !e.target.value,
                        })
                      }
                      className="h-7 rounded border border-input bg-background px-1.5 text-[11px]"
                    >
                      <option value="">通用参考</option>
                      {looks.map((l) => (
                        <option key={l.id} value={l.id}>
                          {l.lookName}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div className="flex items-center justify-between pt-1">
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={busy}
                      className="h-7 px-2 text-[11px]"
                      onClick={() => void handleUpdateAsset(a.id, { isLocked: !a.isLocked })}
                    >
                      {a.isLocked ? <Unlock className="h-3 w-3" /> : <Lock className="h-3 w-3" />}
                      {a.isLocked ? "解锁" : "锁定"}
                    </Button>
                    {confirmDeleteId === a.id ? (
                      <div className="flex items-center gap-1">
                        <Button
                          size="sm"
                          variant="destructive"
                          disabled={busy}
                          className="h-7 px-2 text-[11px]"
                          onClick={() => void handleDeleteAsset(a.id)}
                        >
                          确认删除
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="h-7 px-2 text-[11px]"
                          onClick={() => setConfirmDeleteId(null)}
                        >
                          取消
                        </Button>
                      </div>
                    ) : (
                      <Button
                        size="sm"
                        variant="ghost"
                        disabled={busy || a.isLocked}
                        className="h-7 px-2 text-[11px]"
                        onClick={() => setConfirmDeleteId(a.id)}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-red-400" />
                      </Button>
                    )}
                  </div>
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}

      {/* Lightbox Modal */}
      {lightboxAsset && previews[lightboxAsset.id] && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-6"
          onClick={() => setLightboxAsset(null)}
        >
          <div
            className="relative max-h-[90vh] max-w-4xl rounded-lg border border-border bg-card p-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-2 flex items-center justify-between text-xs">
              <span className="font-medium">
                {lightboxAsset.fileName}（{lightboxAsset.width}×{lightboxAsset.height}）
              </span>
              <Button size="icon" variant="ghost" onClick={() => setLightboxAsset(null)}>
                <X className="h-4 w-4" />
              </Button>
            </div>
            <img
              src={previews[lightboxAsset.id]}
              alt={lightboxAsset.fileName}
              className="max-h-[75vh] w-auto object-contain"
            />
          </div>
        </div>
      )}
    </div>
  );
}
