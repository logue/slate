import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

import type {
  ExportSummary,
  FileListItem,
  ImportSummary,
  ItemFilter,
  RawXmlContext,
  TranslationItem,
  WorkspaceInfo,
  YamlDict
} from '@/types';

/**
 * Composable wrapping all Tauri workspace commands.
 */
export function useWorkspace() {
  /** Open (or create) a workspace SQLite file. */
  async function openWorkspace(path: string): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>('open_workspace', { path });
  }

  /** Close the current workspace. */
  async function closeWorkspace(): Promise<void> {
    return invoke<void>('close_workspace');
  }

  /** Import en directory into the workspace. */
  async function importDirectory(
    enDir: string,
    yamlPath?: string,
    targetLang?: string | null
  ): Promise<ImportSummary> {
    return invoke<ImportSummary>('import_directory', {
      enDir,
      yamlPath: yamlPath ?? null,
      targetLang: targetLang ?? null
    });
  }

  /** Fetch items from the workspace DB. */
  async function getItems(filter: ItemFilter): Promise<TranslationItem[]> {
    return invoke<TranslationItem[]>('get_items', { filter });
  }

  /** Update a single item's translation. */
  async function updateItem(id: number, targetText: string, status: number): Promise<void> {
    return invoke<void>('update_item', { id, targetText, status });
  }

  /** Get the raw XML context for a single item. */
  async function getRawXml(id: number): Promise<RawXmlContext> {
    return invoke<RawXmlContext>('get_raw_xml', { id });
  }

  /** Export translated patches to outputDir. */
  async function exportTranslations(enDir: string, outputDir: string): Promise<ExportSummary> {
    return invoke<ExportSummary>('export_translations', { enDir, outputDir });
  }

  /** Load YAML master dictionary. */
  async function loadYamlDict(path: string): Promise<YamlDict> {
    return invoke<YamlDict>('load_yaml_dict', { path });
  }

  /** Save YAML master dictionary. */
  async function saveYamlDict(path: string, dict: YamlDict): Promise<void> {
    return invoke<void>('save_yaml_dict', { path, dict });
  }

  /** Derive the workspace SQLite path from the chosen XUI en directory. */
  async function resolveWorkspacePath(xuiDir: string): Promise<string> {
    return invoke<string>('resolve_workspace_path', { xuiDir });
  }

  /**
   * Return language subdirectories available under `xuiParentDir`
   * (the parent of the `en` folder, i.e. the `xui` directory).
   */
  async function getAvailableLangs(xuiParentDir: string): Promise<string[]> {
    return invoke<string[]>('get_available_langs', { xuiParentDir });
  }

  /**
   * Fill `target_text` for unprocessed items from an existing language
   * directory.  Already-translated items are NOT overwritten.
   * Returns the number of updated rows.
   */
  async function loadLangToWorkspace(enDir: string, targetLang: string): Promise<number> {
    return invoke<number>('load_lang_to_workspace', { enDir, targetLang });
  }

  /** Return a per-file summary (total / translated / unprocessed counts). */
  async function getFileList(): Promise<FileListItem[]> {
    return invoke<FileListItem[]>('get_file_list');
  }

  /** Resolve the XUI en directory from a viewer project root. */
  async function resolveXuiEnDir(projectRoot: string): Promise<string> {
    return invoke<string>('resolve_xui_en_dir', { projectRoot });
  }

  // ── Dialog helpers (Tauri plugin-dialog) ──────────────────────────────────

  /** Open a folder picker to select the XUI en directory. */
  async function pickXuiDirectory(): Promise<string | null> {
    const result = await open({ directory: true, multiple: false });
    return typeof result === 'string' ? result : null;
  }

  /** Open a folder picker to select a generic output directory. */
  async function pickDirectory(): Promise<string | null> {
    const result = await open({ directory: true, multiple: false });
    return typeof result === 'string' ? result : null;
  }

  /** Open a file picker to select a YAML dictionary file. */
  async function pickYamlFile(): Promise<string | null> {
    const result = await open({
      multiple: false,
      filters: [{ name: 'YAML', extensions: ['yaml', 'yml'] }]
    });
    return typeof result === 'string' ? result : null;
  }

  return {
    openWorkspace,
    closeWorkspace,
    importDirectory,
    getItems,
    updateItem,
    getRawXml,
    getFileList,
    resolveXuiEnDir,
    exportTranslations,
    loadYamlDict,
    saveYamlDict,
    resolveWorkspacePath,
    getAvailableLangs,
    loadLangToWorkspace,
    pickXuiDirectory,
    pickDirectory,
    pickYamlFile
  };
}
