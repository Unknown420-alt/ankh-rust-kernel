import sqlite3
import json

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 6b. SURPRISING CONNECTIONS - kernel cross-module
# ======================================================================
print("=" * 80)
print("SECTION 6b: KERNEL CROSS-MODULE CONNECTIONS")
print("=" * 80)

# Rust src/ cross-module edges
print("\n--- src/ Rust Cross-Module Edges ---")
cur.execute("""
    SELECT e.source_qualified, e.target_qualified, e.kind,
           n1.file_path as src_file, n2.file_path as tgt_file
    FROM edges e
    JOIN nodes n1 ON e.source_qualified = n1.qualified_name
    JOIN nodes n2 ON e.target_qualified = n2.qualified_name
    WHERE n1.language = 'rust' AND n2.language = 'rust'
    AND n1.file_path != n2.file_path
    AND e.kind = 'CALLS'
    AND n1.file_path LIKE '%/src/%'
    AND n2.file_path LIKE '%/src/%'
    AND (
        (n1.file_path LIKE '%arch%' AND n2.file_path NOT LIKE '%arch%')
        OR (n1.file_path NOT LIKE '%arch%' AND n2.file_path LIKE '%arch%')
        OR (n1.file_path LIKE '%kernel%' AND n2.file_path NOT LIKE '%kernel%')
        OR (n1.file_path NOT LIKE '%kernel%' AND n2.file_path LIKE '%kernel%')
    )
    ORDER BY n1.file_path
    LIMIT 40
""")
for r in cur.fetchall():
    src_short = r['src_file'].replace('E:\\vmtest\\kerneltest1\\', '')
    tgt_short = r['tgt_file'].replace('E:\\vmtest\\kerneltest1\\', '')
    print(f"  {r['source_qualified'].split('::')[-1]} -> {r['target_qualified'].split('::')[-1]}")
    print(f"    {src_short} -> {tgt_short}")

conn.close()
