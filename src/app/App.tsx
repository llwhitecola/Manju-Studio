import { lazy, Suspense, useEffect, useState } from "react";
import {
  Activity,
  AlertCircle,
  BookMarked,
  BookOpen,
  BookText,
  BrainCircuit,
  Clapperboard,
  Cpu,
  Download,
  FileUp,
  Film,
  FolderKanban,
  LayoutDashboard,
  Palette,
  Plus,
  Settings,
  Settings2,
  ShieldAlert,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { DashboardPage } from "@/features/dashboard/DashboardPage";
import { CreateProjectModal } from "@/features/projects/CreateProjectModal";
import { ProjectListPage } from "@/features/projects/ProjectListPage";
import { ProjectSettingsPage } from "@/features/projects/ProjectSettingsPage";
import { FirstRunWizardModal } from "@/features/settings/FirstRunWizardModal";

const AdaptationPlanPage = lazy(() =>
  import("@/features/adaptation/AdaptationPlanPage").then((m) => ({ default: m.AdaptationPlanPage }))
);
const AnalysisDashboardPage = lazy(() =>
  import("@/features/analysis/AnalysisDashboardPage").then((m) => ({
    default: m.AnalysisDashboardPage,
  }))
);
const StoryBiblePage = lazy(() =>
  import("@/features/bible/StoryBiblePage").then((m) => ({ default: m.StoryBiblePage }))
);
const CharacterVisualBiblePage = lazy(() =>
  import("@/features/visual-bible/CharacterVisualBiblePage").then((m) => ({
    default: m.CharacterVisualBiblePage,
  }))
);
const ExportCenterPage = lazy(() =>
  import("@/features/export/ExportCenterPage").then((m) => ({ default: m.ExportCenterPage }))
);
const NovelImportPage = lazy(() =>
  import("@/features/import/NovelImportPage").then((m) => ({ default: m.NovelImportPage }))
);
const ModelSettingsPage = lazy(() =>
  import("@/features/models/ModelSettingsPage").then((m) => ({ default: m.ModelSettingsPage }))
);
const NovelReaderPage = lazy(() =>
  import("@/features/reader/NovelReaderPage").then((m) => ({ default: m.NovelReaderPage }))
);
const QualityReviewPage = lazy(() =>
  import("@/features/review/QualityReviewPage").then((m) => ({ default: m.QualityReviewPage }))
);
const ScriptEditorPage = lazy(() =>
  import("@/features/script-editor/ScriptEditorPage").then((m) => ({ default: m.ScriptEditorPage }))
);
const SettingsPage = lazy(() =>
  import("@/features/settings/SettingsPage").then((m) => ({ default: m.SettingsPage }))
);
const TaskCenterPage = lazy(() =>
  import("@/features/tasks/TaskCenterPage").then((m) => ({ default: m.TaskCenterPage }))
);
import { ipc } from "@/lib/ipc/client";
import { PRIVACY_LABELS } from "@/lib/ipc/types";
import { useAppStore, type NavPage } from "@/stores/useAppStore";

const NAV_ITEMS: Array<{ id: NavPage; label: string; icon: typeof LayoutDashboard }> = [
  { id: "dashboard", label: "工作台首页", icon: LayoutDashboard },
  { id: "projects", label: "项目管理", icon: FolderKanban },
  { id: "project-settings", label: "项目详情与设置", icon: Settings2 },
  { id: "import", label: "小说导入", icon: FileUp },
  { id: "reader", label: "章节阅读器", icon: BookText },
  { id: "analysis", label: "小说分析", icon: BrainCircuit },
  { id: "bible", label: "小说圣经", icon: BookMarked },
  { id: "visual-bible", label: "人物视觉设定", icon: Palette },
  { id: "adaptation", label: "改编规划", icon: Clapperboard },
  { id: "script-editor", label: "分集剧本", icon: Film },
  { id: "review", label: "质量审核", icon: ShieldAlert },
  { id: "export", label: "导出与备份", icon: Download },
  { id: "models", label: "模型管理", icon: Cpu },
  { id: "tasks", label: "AI 任务中心", icon: Activity },
  { id: "settings", label: "软件设置", icon: Settings },
];

export function App() {
  const activePage = useAppStore((s) => s.activePage);
  const setActivePage = useAppStore((s) => s.setActivePage);
  const bootstrap = useAppStore((s) => s.bootstrap);
  const activeProject = useAppStore((s) => s.activeProject);
  const jobs = useAppStore((s) => s.jobs);
  const loading = useAppStore((s) => s.loading);
  const savingState = useAppStore((s) => s.savingState);
  const errorMessage = useAppStore((s) => s.errorMessage);
  const clearError = useAppStore((s) => s.clearError);
  const initializeApp = useAppStore((s) => s.initializeApp);
  const refreshProjects = useAppStore((s) => s.refreshProjects);

  const [createOpen, setCreateOpen] = useState(false);
  const [wizardOpen, setWizardOpen] = useState(false);

  useEffect(() => {
    if (bootstrap && !bootstrap.onboardingCompleted) {
      setWizardOpen(true);
    }
  }, [bootstrap]);

  useEffect(() => {
    void initializeApp();
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void ipc
      .onProjectChanged(() => {
        void refreshProjects();
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        // Non-Tauri browser preview ignores Tauri event listener
      });

    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, [initializeApp, refreshProjects]);

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-background text-foreground">
      {/* Top Bar */}
      <header className="flex h-12 shrink-0 items-center justify-between border-b border-border bg-card px-4">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2 font-semibold tracking-tight">
            <BookOpen className="h-4 w-4 text-primary" />
            <span>Manju Studio</span>
          </div>
          <span className="text-muted-foreground">/</span>
          <span className="max-w-[260px] truncate text-sm text-foreground">
            {activeProject ? activeProject.name : "未选择项目"}
          </span>
          {activeProject && (
            <Badge variant={activeProject.status === "active" ? "success" : "secondary"}>
              {activeProject.status === "active" ? "进行中" : "已归档"}
            </Badge>
          )}
        </div>

        <div className="flex items-center gap-3 text-xs">
          {bootstrap && (
            <Badge variant="outline">
              {PRIVACY_LABELS[bootstrap.privacyMode]}
            </Badge>
          )}
          <Badge variant="secondary">
            模型：{bootstrap?.modelProfileCount ?? 0} 已启用
          </Badge>
          <Button size="sm" onClick={() => setCreateOpen(true)}>
            <Plus className="h-3.5 w-3.5" />
            新建项目
          </Button>
        </div>
      </header>

      {/* Main Content Area */}
      <div className="flex min-h-0 flex-1">
        {/* Left Fixed Sidebar */}
        <aside className="flex w-56 shrink-0 flex-col border-r border-border bg-card/60 p-3">
          <nav className="space-y-1">
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const isActive = activePage === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setActivePage(item.id)}
                  className={`flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-sm font-medium transition-colors ${
                    isActive
                      ? "bg-primary/15 text-primary"
                      : "text-muted-foreground hover:bg-accent hover:text-foreground"
                  }`}
                >
                  <Icon className="h-4 w-4" />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </nav>

          <div className="mt-auto rounded-md border border-border bg-background/50 p-3 text-[11px] text-muted-foreground space-y-1">
            <div className="font-medium text-foreground">Manju Studio · V{bootstrap?.appVersion ?? "1.0.0"}</div>
            <div>SQLite WAL + 外键已启用</div>
            <div className="truncate font-mono" title={bootstrap?.dataRoot}>
              {bootstrap?.dataRoot ?? "正在连接 Rust 后端..."}
            </div>
          </div>
        </aside>

        {/* Central Workspace */}
        <main className="flex-1 overflow-y-auto p-6">
          {errorMessage && (
            <div className="mb-4 flex items-center justify-between rounded-md border border-destructive/40 bg-destructive/15 px-4 py-2.5 text-xs text-red-200">
              <div className="flex items-center gap-2">
                <AlertCircle className="h-4 w-4 shrink-0" />
                <span>{errorMessage}</span>
              </div>
              <button type="button" onClick={clearError} aria-label="关闭错误提示">
                <X className="h-4 w-4" />
              </button>
            </div>
          )}

          {loading && !bootstrap ? (
            <div className="flex h-64 items-center justify-center text-sm text-muted-foreground">
              正在初始化本地工作站与 SQLite 数据库...
            </div>
          ) : (
            <div className="mx-auto max-w-6xl">
              <Suspense
                fallback={
                  <div className="flex h-64 items-center justify-center text-xs text-muted-foreground">
                    正在加载工作台模块...
                  </div>
                }
              >
                {activePage === "dashboard" && (
                  <DashboardPage onOpenCreate={() => setCreateOpen(true)} />
                )}
                {activePage === "projects" && (
                  <ProjectListPage onOpenCreate={() => setCreateOpen(true)} />
                )}
                {activePage === "project-settings" && (
                  <ProjectSettingsPage key={activeProject?.id ?? "none"} />
                )}
                {activePage === "import" && <NovelImportPage key={activeProject?.id ?? "none"} />}
                {activePage === "reader" && <NovelReaderPage key={activeProject?.id ?? "none"} />}
                {activePage === "analysis" && (
                  <AnalysisDashboardPage key={activeProject?.id ?? "none"} />
                )}
                {activePage === "bible" && <StoryBiblePage key={activeProject?.id ?? "none"} />}
                {activePage === "visual-bible" && (
                  <CharacterVisualBiblePage key={activeProject?.id ?? "none"} />
                )}
                {activePage === "adaptation" && (
                  <AdaptationPlanPage key={activeProject?.id ?? "none"} />
                )}
                {activePage === "script-editor" && (
                  <ScriptEditorPage key={activeProject?.id ?? "none"} />
                )}
                {activePage === "review" && <QualityReviewPage key={activeProject?.id ?? "none"} />}
                {activePage === "export" && <ExportCenterPage />}
                {activePage === "models" && <ModelSettingsPage />}
                {activePage === "tasks" && <TaskCenterPage key={activeProject?.id ?? "none"} />}
                {activePage === "settings" && (
                  <SettingsPage onOpenWizard={() => setWizardOpen(true)} />
                )}
              </Suspense>
            </div>
          )}
        </main>
      </div>

      {/* Bottom Task Status Bar */}
      <footer className="flex h-7 shrink-0 items-center justify-between border-t border-border bg-card px-4 text-[11px] text-muted-foreground">
        <div className="flex items-center gap-4">
          <span>
            存储状态：
            {savingState === "saving"
              ? "正在写入 SQLite..."
              : savingState === "saved"
                ? "已持久化"
                : savingState === "error"
                  ? "保存失败"
                  : "就绪"}
          </span>
          <span>当前项目任务：{jobs.length} 条</span>
        </div>
        <div className="flex items-center gap-3 font-mono">
          <span>FTS5 Trigram: {bootstrap?.fts5TrigramReady ? "ON" : "OFF"}</span>
          <span>Tauri 2 + Rust Core</span>
        </div>
      </footer>

      <CreateProjectModal open={createOpen} onClose={() => setCreateOpen(false)} />
      <FirstRunWizardModal open={wizardOpen} onClose={() => setWizardOpen(false)} />
    </div>
  );
}
