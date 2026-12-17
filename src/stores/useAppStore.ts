import { create } from "zustand";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  AppBootstrapInfo,
  CreateProjectInput,
  JobSummary,
  ModelProfileSummary,
  PrivacyMode,
  ProjectDetail,
  ProjectStatus,
  ProjectSummary,
  UpdateProjectInput,
} from "@/lib/ipc/types";

export type NavPage =
  | "dashboard"
  | "projects"
  | "project-settings"
  | "import"
  | "reader"
  | "analysis"
  | "bible"
  | "visual-bible"
  | "adaptation"
  | "script-editor"
  | "review"
  | "export"
  | "models"
  | "tasks"
  | "settings";

export interface ReaderJumpTarget {
  chapterId: string;
  segmentId: string;
  segmentIndex: number;
}

interface AppStore {
  activePage: NavPage;
  bootstrap: AppBootstrapInfo | null;
  projects: ProjectSummary[];
  activeProject: ProjectDetail | null;
  models: ModelProfileSummary[];
  jobs: JobSummary[];
  searchQuery: string;
  statusFilter: "all" | ProjectStatus;
  loading: boolean;
  savingState: "idle" | "saving" | "saved" | "error";
  errorMessage: string | null;
  readerJumpTarget: ReaderJumpTarget | null;

  setActivePage: (page: NavPage) => void;
  jumpToReaderEvidence: (target: ReaderJumpTarget) => void;
  clearReaderJumpTarget: () => void;
  setSearchQuery: (q: string) => void;
  setStatusFilter: (status: "all" | ProjectStatus) => void;
  clearError: () => void;

  initializeApp: () => Promise<void>;
  refreshProjects: () => Promise<void>;
  selectProject: (id: string, navigateToSettings?: boolean) => Promise<void>;
  createProject: (input: CreateProjectInput) => Promise<ProjectDetail | null>;
  updateProject: (input: UpdateProjectInput) => Promise<ProjectDetail | null>;
  toggleArchiveProject: (id: string, archived: boolean) => Promise<void>;
  duplicateProject: (id: string) => Promise<void>;
  deleteProject: (id: string, confirmName: string) => Promise<boolean>;
  updatePrivacyMode: (mode: PrivacyMode) => Promise<void>;
  refreshModels: () => Promise<void>;
  refreshJobs: () => Promise<void>;
}

function formatError(err: unknown): string {
  if (err instanceof IpcError) {
    return `[${err.code}] ${err.message}`;
  }
  return err instanceof Error ? err.message : String(err);
}

let selectProjectSeq = 0;

export const useAppStore = create<AppStore>((set, get) => ({
  activePage: "dashboard",
  bootstrap: null,
  projects: [],
  activeProject: null,
  models: [],
  jobs: [],
  searchQuery: "",
  statusFilter: "all",
  loading: false,
  savingState: "idle",
  errorMessage: null,
  readerJumpTarget: null,

  setActivePage: (page) => set({ activePage: page }),
  jumpToReaderEvidence: (target) => set({ readerJumpTarget: target, activePage: "reader" }),
  clearReaderJumpTarget: () => set({ readerJumpTarget: null }),
  setSearchQuery: (q) => set({ searchQuery: q }),
  setStatusFilter: (status) => set({ statusFilter: status }),
  clearError: () => set({ errorMessage: null }),

  initializeApp: async () => {
    set({ loading: true, errorMessage: null });
    try {
      const [bootstrap, projects, models] = await Promise.all([
        ipc.appBootstrap(),
        ipc.projectList(),
        ipc.modelProfileList(),
      ]);
      set({ bootstrap, projects, models, loading: false });
      const active = get().activeProject;
      if (!active && projects.length > 0) {
        await get().selectProject(projects[0].id, false);
      }
    } catch (err) {
      set({ loading: false, errorMessage: formatError(err) });
    }
  },

  refreshProjects: async () => {
    try {
      const { searchQuery, statusFilter } = get();
      const [projects, bootstrap] = await Promise.all([
        ipc.projectList({
          search: searchQuery || undefined,
          status: statusFilter === "all" ? undefined : statusFilter,
        }),
        ipc.appBootstrap(),
      ]);
      set({ projects, bootstrap });
    } catch (err) {
      set({ errorMessage: formatError(err) });
    }
  },

  selectProject: async (id, navigateToSettings = false) => {
    const reqSeq = ++selectProjectSeq;
    set({ loading: true, errorMessage: null });
    try {
      const [detail, jobs] = await Promise.all([
        ipc.projectGet(id),
        ipc.jobList(id),
      ]);
      if (reqSeq !== selectProjectSeq) return;
      set({
        activeProject: detail,
        jobs,
        loading: false,
        ...(navigateToSettings ? { activePage: "project-settings" as NavPage } : {}),
      });
    } catch (err) {
      if (reqSeq !== selectProjectSeq) return;
      set({ loading: false, errorMessage: formatError(err) });
    }
  },

  createProject: async (input) => {
    set({ savingState: "saving", errorMessage: null });
    try {
      const created = await ipc.projectCreate(input);
      set({
        activeProject: created,
        jobs: [],
        savingState: "saved",
        activePage: "project-settings",
      });
      await get().refreshProjects();
      return created;
    } catch (err) {
      set({ savingState: "error", errorMessage: formatError(err) });
      return null;
    }
  },

  updateProject: async (input) => {
    set({ savingState: "saving", errorMessage: null });
    try {
      const updated = await ipc.projectUpdate(input);
      set({ activeProject: updated, savingState: "saved" });
      await get().refreshProjects();
      return updated;
    } catch (err) {
      set({ savingState: "error", errorMessage: formatError(err) });
      return null;
    }
  },

  toggleArchiveProject: async (id, archived) => {
    set({ savingState: "saving", errorMessage: null });
    try {
      const updated = await ipc.projectArchive(id, archived);
      const current = get().activeProject;
      set({
        activeProject: current?.id === id ? updated : current,
        savingState: "saved",
      });
      await get().refreshProjects();
    } catch (err) {
      set({ savingState: "error", errorMessage: formatError(err) });
    }
  },

  duplicateProject: async (id) => {
    set({ savingState: "saving", errorMessage: null });
    try {
      const dup = await ipc.projectDuplicate(id);
      set({ activeProject: dup, jobs: [], savingState: "saved" });
      await get().refreshProjects();
    } catch (err) {
      set({ savingState: "error", errorMessage: formatError(err) });
    }
  },

  deleteProject: async (id, confirmName) => {
    set({ savingState: "saving", errorMessage: null });
    try {
      await ipc.projectDelete(id, confirmName);
      const current = get().activeProject;
      set({
        activeProject: current?.id === id ? null : current,
        jobs: current?.id === id ? [] : get().jobs,
        savingState: "saved",
      });
      await get().refreshProjects();
      return true;
    } catch (err) {
      set({ savingState: "error", errorMessage: formatError(err) });
      return false;
    }
  },

  updatePrivacyMode: async (mode) => {
    set({ savingState: "saving", errorMessage: null });
    try {
      const updatedMode = await ipc.privacyPolicyUpdate(mode);
      const boot = get().bootstrap;
      if (boot) {
        set({
          bootstrap: { ...boot, privacyMode: updatedMode },
          savingState: "saved",
        });
      }
    } catch (err) {
      set({ savingState: "error", errorMessage: formatError(err) });
    }
  },

  refreshModels: async () => {
    try {
      const models = await ipc.modelProfileList();
      set({ models });
    } catch (err) {
      set({ errorMessage: formatError(err) });
    }
  },

  refreshJobs: async () => {
    const active = get().activeProject;
    if (!active) {
      set({ jobs: [] });
      return;
    }
    try {
      const jobs = await ipc.jobList(active.id);
      set({ jobs });
    } catch (err) {
      set({ errorMessage: formatError(err) });
    }
  },
}));
