// TranslationStatus is both a value (const) and a type — export as value only
export { TranslationStatus } from './TranslationStatus';

/** Summary of a single file in the workspace */
export interface FileListItem {
  file_path: string;
  total: number;
  translated: number;
  unprocessed: number;
}

/** A single translatable item from the SQLite DB */
export interface TranslationItem {
  id: number;
  file_path: string;
  element_name: string;
  en_text: string | null;
  target_text: string | null;
  status: number;
  is_layout_locked: boolean;
  raw_xml_segment: string | null;
  xpath: string | null;
  line_number: number | null;
}

/** Filter for get_items */
export interface ItemFilter {
  file_path?: string;
  status?: number;
  search?: string;
  page?: number;
  per_page?: number;
}

/** Returned by open_workspace */
export interface WorkspaceInfo {
  path: string;
  item_count: number;
}

/** Returned by import_directory */
export interface ImportSummary {
  files_scanned: number;
  items_imported: number;
  items_skipped: number;
}

/** Returned by export_translations */
export interface ExportSummary {
  files_written: number;
  items_exported: number;
}

/** Returned by get_raw_xml */
export interface RawXmlContext {
  xml: string;
  line_number: number;
}

/** YAML master dictionary */
export interface YamlDict {
  global_replacements: Record<string, string>;
  file_exceptions: Record<string, FileException>;
}

export interface FileException {
  layout_locked: boolean;
  skip: boolean;
}
