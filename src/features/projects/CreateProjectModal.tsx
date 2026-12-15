import { useState } from "react";
import { X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input, Textarea } from "@/components/ui/input";
import { FIDELITY_LABELS, type FidelityLevel } from "@/lib/ipc/types";
import { useAppStore } from "@/stores/useAppStore";

interface CreateProjectModalProps {
  open: boolean;
  onClose: () => void;
}

export function CreateProjectModal({ open, onClose }: CreateProjectModalProps) {
  const createProject = useAppStore((s) => s.createProject);
  const [name, setName] = useState("");
  const [sourceTitle, setSourceTitle] = useState("");
  const [description, setDescription] = useState("");
  const [targetEpisodeDuration, setTargetEpisodeDuration] = useState(120);
  const [fidelityLevel, setFidelityLevel] = useState<FidelityLevel>("faithful");
  const [submitting, setSubmitting] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  if (!open) return null;

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setLocalError(null);
    if (!name.trim()) {
      setLocalError("请输入项目名称");
      return;
    }
    if (targetEpisodeDuration < 60 || targetEpisodeDuration > 180) {
      setLocalError("单集目标时长需在 60～180 秒之间");
      return;
    }

    setSubmitting(true);
    const created = await createProject({
      name: name.trim(),
      sourceTitle: sourceTitle.trim(),
      description: description.trim(),
      targetEpisodeDuration,
      fidelityLevel,
    });
    setSubmitting(false);

    if (created) {
      setName("");
      setSourceTitle("");
      setDescription("");
      setTargetEpisodeDuration(120);
      setFidelityLevel("faithful");
      onClose();
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
      <div className="w-full max-w-lg rounded-lg border border-border bg-card shadow-2xl">
        <div className="flex items-center justify-between border-b border-border px-5 py-4">
          <div>
            <h2 className="text-base font-semibold">新建改编项目</h2>
            <p className="text-xs text-muted-foreground">
              将自动在本地创建独立项目目录与专属 project.db
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="关闭">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4 p-5">
          {localError && (
            <div className="rounded-md border border-destructive/40 bg-destructive/15 px-3 py-2 text-xs text-red-200">
              {localError}
            </div>
          )}

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-foreground">项目名称 *</label>
            <Input
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="例如：青云问道·第一季"
              maxLength={120}
              autoFocus
            />
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-foreground">原著书名</label>
            <Input
              value={sourceTitle}
              onChange={(e) => setSourceTitle(e.target.value)}
              placeholder="例如：青云问道（完整版）"
              maxLength={200}
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <label className="text-xs font-medium text-foreground">目标单集时长（秒）</label>
              <Input
                type="number"
                min={60}
                max={180}
                value={targetEpisodeDuration}
                onChange={(e) => setTargetEpisodeDuration(Number(e.target.value))}
              />
            </div>

            <div className="space-y-1.5">
              <label className="text-xs font-medium text-foreground">原著还原程度</label>
              <select
                value={fidelityLevel}
                onChange={(e) => setFidelityLevel(e.target.value as FidelityLevel)}
                className="flex h-9 w-full rounded-md border border-input bg-background px-3 py-1 text-sm text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                {(Object.keys(FIDELITY_LABELS) as FidelityLevel[]).map((key) => (
                  <option key={key} value={key}>
                    {FIDELITY_LABELS[key]}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-medium text-foreground">项目简介</label>
            <Textarea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="简要记录改编方向、受众或核心看点..."
              rows={3}
              maxLength={2000}
            />
          </div>

          <div className="flex justify-end gap-2 pt-2">
            <Button type="button" variant="outline" onClick={onClose}>
              取消
            </Button>
            <Button type="submit" disabled={submitting}>
              {submitting ? "正在初始化项目..." : "创建项目"}
            </Button>
          </div>
        </form>
      </div>
    </div>
  );
}
