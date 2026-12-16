# Manju Studio — 性能基准记录（BENCHMARKS）

本文件记录长篇小说导入、章节识别、SQLite 入库及全文检索的分级性能基准，用于后续版本对比并防止性能退化。

## 1. 长篇小说分级导入与检索基准（V1.0.1 / Debug 构建）

- **测试套件**：`crates/manju-core/tests/p1_import_stress.rs`（`test_l1_to_l4_tiered_novel_import_stress_and_benchmark`）
- **运行平台**：Windows 10/11 x64，本地 SSD，SQLite WAL + FTS5 `trigram` + 短词参数化 `LIKE`
- **构建配置**：`cargo test`（`dev` profile，未开启 Release 优化；实际 Release 构建更快）

| 测试级别 | 实际字数 | 章节数 | 解析与识别耗时 (`preview_ms`) | 数据库入库与索引耗时 (`commit_ms`) | FTS5 Trigram 检索 (`fts5_ms`) | 短词 LIKE 回退 (`like_ms`) |
|---|---:|---:|---:|---:|---:|---:|
| **L1**（1 万字） | 10,749 | 10 | 9 ms | 28 ms | 1 ms | < 1 ms |
| **L2**（10 万字） | 107,769 | 50 | 29 ms | 220 ms | 1 ms | 2 ms |
| **L3**（30 万字） | 318,469 | 100 | 65 ms | 657 ms | 1 ms | 8 ms |
| **L4**（50 万字） | 529,169 | 150 | 90 ms | 1,283 ms | 1 ms | 15 ms |

## 2. 边界与容错覆盖矩阵

- [x] UTF-8 / UTF-8 BOM（首章标题自动剥离 BOM）
- [x] GBK / GB18030 自动检测与手动编码覆盖（错误覆盖返回 `IMPORT_PARSE_ERROR`，绝不静默丢字）
- [x] DOCX / EPUB（10 万字 TXT + 30 万字 DOCX + 50 万字 EPUB 混合压测，见 `stage2_import.rs`）
- [x] 特殊章节名（`楔子`、`番外`、`Chapter N`）与重复章节名（无唯一键冲突）
- [x] 无章节标题连续长文本（安全退化为单章，零丢字）
- [x] 导入取消与损坏文件失败（`project.db` 零残留半成品记录）
- [x] 后台 `spawn_blocking` + 进度回调（`preview` 与 `commit` 均持续推送进度，不阻塞 UI 主线程）
