# SLate: SecondLife XUI Localization Workbench

## 1. プロジェクト概要

SecondLife用ビューアー（Alchemy, Firestorm等）のUI定義言語であるXUI (XML) を効率的に翻訳・最適化するためのデスクトップツール。

### 核心コンセプト

- 引き算の美学: en-us をマスターとし、翻訳・変更がない要素は出力ファイルから完全に削除（フォールバックを優先）。
- 職人品質の維持: Preferences を「初期設定」とするような独自の翻訳ポリシーをYAMLで一元管理。
- コンテキストの可視化: 自作の vue-codemirror6 を用い、生ソースを確認しながらの精密な翻訳。

### アーキテクチャ方針

- **フロントエンドは UI 表示のみ**。XML の読み書き・SQLite の操作・YAML の管理はすべて Rust バックエンドが担い、Tauri コマンドを経由してフロントと通信する。
- フロントエンドから直接 SQLite を叩く実装（`tauri-plugin-sql`）は使用しない。

## 2. 技術スタック

| 層       | 技術                                                                                                                   |
| -------- | ---------------------------------------------------------------------------------------------------------------------- |
| Runtime  | [Tauri](https://tauri.app/) v2 (Rust + WebView)                                                                        |
| Frontend | [Vuetify](https://vuetifyjs.com/) 4, [vue-codemirror6](https://www.npmjs.com/package/vue-codemirror6), Pinia, vue-i18n |
| Backend  | [Rust](https://www.rust-lang.org/) (edition 2024)                                                                      |
| DB       | SQLite ([rusqlite](https://crates.io/crates/rusqlite) + bundled feature)                                               |
| YAML     | [serde_yml](https://crates.io/crates/serde_yml)                                                                        |
| XML      | [quick-xml](https://crates.io/crates/quick-xml)                                                                        |

## 3. データ構造 & ワークフロー

### A. 内部SQLiteテーブル (Workspace)

デフォルト保存先: ユーザーの **Documents ディレクトリ** (`~/Documents/slate/`)。
AppData 等への保存はアンインストール後にゴミデータが残るため使用しない。

高速な検索・フィルタリング・CodeMirror用スニペット保持に使用。

```sql
CREATE TABLE items (
  id             INTEGER PRIMARY KEY AUTOINCREMENT,
  file_path      TEXT    NOT NULL,
  element_name   TEXT    NOT NULL,
  en_text        TEXT,
  ja_text        TEXT,
  status         INTEGER NOT NULL DEFAULT 0,  -- TranslationStatus enum
  is_layout_locked INTEGER NOT NULL DEFAULT 0, -- bool (0/1)
  raw_xml_segment TEXT,
  xpath          TEXT,
  line_number    INTEGER
);
```

#### TranslationStatus（`status` カラム）

Rust 側は enum、フロントエンド側は union 型で定義する。

```rust
// backend: backend/src/types.rs
#[repr(i32)]
pub enum TranslationStatus {
    Unprocessed = 0,
    Translated  = 1,
    Skip        = 2,
    Review      = 3,
}
```

```typescript
// frontend: src/types/TranslationStatus.ts
export type TranslationStatus = 0 | 1 | 2 | 3;
export const TranslationStatus = {
  Unprocessed: 0,
  Translated: 1,
  Skip: 2,
  Review: 3,
} as const;
```

### B. マスターデータ (YAML)

人間が読み書き・Git管理するための永続辞書。

- `global_replacements`: 共通用語（例: Preferences -> 初期設定）
- `file_exceptions`: ファイル単位のレイアウト維持属性や特殊処理フラグ

### C. 処理フロー

1. **Import**: `import_directory` コマンドで en ディレクトリをスキャン。XMLをパースしSQLiteへ。YAMLと突き合わせ。
2. **Translate**: `get_items` / `update_item` コマンドで v-data-table 経由で編集。
3. **Context**: `get_raw_xml` コマンドで vue-codemirror6 用の周辺 XML を取得。
4. **Export**: `export_translations` コマンドで翻訳済 or レイアウト維持フラグありの要素のみ抽出・書き出し。

## 4. Tauri コマンド仕様

すべての I/O は Rust を経由する。フロントエンドは `invoke()` のみでバックエンドと通信する。

| コマンド名            | 引数                                    | 戻り値                 | 説明                                        |
| --------------------- | --------------------------------------- | ---------------------- | ------------------------------------------- |
| `open_workspace`      | `path: String`                          | `WorkspaceInfo`        | SQLite ファイルを開く（なければ新規作成）   |
| `close_workspace`     | なし                                    | `()`                   | DB 接続を閉じる                             |
| `import_directory`    | `en_dir: String`                        | `ImportSummary`        | en ディレクトリをスキャンして DB に取り込む |
| `get_items`           | `filter: ItemFilter`                    | `Vec<TranslationItem>` | フィルタ付き一覧取得                        |
| `update_item`         | `id: i64, ja_text: String, status: i32` | `()`                   | 翻訳テキストとステータスを更新              |
| `get_raw_xml`         | `id: i64`                               | `RawXmlContext`        | CodeMirror 表示用の周辺 XML と行番号を取得  |
| `export_translations` | `output_dir: String`                    | `ExportSummary`        | 翻訳パッチファイルを書き出す                |
| `load_yaml_dict`      | `path: String`                          | `YamlDict`             | YAML マスター辞書を読み込む                 |
| `save_yaml_dict`      | `path: String, dict: YamlDict`          | `()`                   | YAML マスター辞書を保存する                 |

## 5. AppError バリアント

`backend/src/error.rs` に定義する。

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("XML parse error: {0}")]
    XmlParse(String),

    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("YAML error: {0}")]
    Yaml(String),

    #[error("No workspace open")]
    NoWorkspace,

    #[error("Item not found: id={0}")]
    NotFound(i64),

    #[error("Base64 decode error: {0}")]
    Base64(String),
}
```

## 6. 特殊仕様（重要）

- **Base64 HTML**: `initial_url` 属性などは、HTMLとしてデコード編集し、出力時に再度 Data URI 化する。
- **属性フィルタ**: `name` 属性は常に保持。それ以外（`left`, `width` 等）は `is_layout_locked` フラグがない限り、日本語化ファイルからは削除する。
- **データ混在回避**: `translate="false"` 要素や、スタッフ名リスト等の「データ」セクションは、YAMLでスキップ設定し、パッチファイルに含めない。

## 7. i18n

対応言語は **英語（en）と日本語（ja）の2言語のみ**。
ロケールファイル: `frontend/src/locales/{en,ja}.yaml`

## 8. 実装ロードマップ

- [ ] Phase 1: Rust Importer
  - `AppError` バリアント定義
  - `TranslationStatus` enum 定義
  - quick-xml による XML パース
  - rusqlite による SQLite 書き込み（`open_workspace`, `import_directory`）
- [ ] Phase 2: Translation Grid
  - `get_items` / `update_item` コマンド実装
  - フロントエンド: v-data-table による一覧表示と行内編集
- [ ] Phase 3: Context Viewer
  - `get_raw_xml` コマンド実装
  - フロントエンド: vue-codemirror6 ダイアログ表示・該当行スクロール
- [ ] Phase 4: Optimization Exporter
  - `export_translations` コマンド実装（属性フィルタ・Base64処理を含む）
  - `load_yaml_dict` / `save_yaml_dict` コマンド実装
