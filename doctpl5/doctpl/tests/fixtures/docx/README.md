# DOCX Fixtures

This directory documents the DOCX fixture strategy.
Generated DOCX binaries are not committed.

## Correctness fixtures

- `invoice_header_footer` - verifies rendering in the main document, header, and footer
- `table_loop` - verifies repeated table rows and control-row removal
- `fragmented_runs` - verifies expressions fragmented across Word runs

## Benchmark fixtures

- `benchmark_template_baseline`
- `benchmark_archive_10mb`
- `benchmark_archive_100mb`

The main focus is archive-size benchmarking. The template baseline case exists only as a lightweight control,
since template-size pressure is already benchmarked in `xmljinja`.

## Regenerating fixtures

Run:

```bash
cargo run --bin generate_docx_fixtures target/docx-fixtures
```

The generator writes `template.docx`, `data.json`, and `assertions.json` for each fixture
into the output directory you provide.
