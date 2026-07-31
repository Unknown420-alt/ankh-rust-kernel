import sqlite3
import json
import os

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# Let me look at actual file paths for src/ rust files
print("--- Rust files in src/ ---")
cur.execute("""
    SELECT DISTINCT file_path
    FROM nodes
    WHERE language = 'rust' AND file_path LIKE '%/src/%'
    ORDER BY file_path
""")
for r in cur.fetchall():
    # Make path relative
    p = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    print(f"  {p}")

print("\n--- All CALLS edges between different src/ Rust files ---")
cur.execute("""
    SELECT e.source_qualified, e.target_qualified, e.kind,
           n1.file_path as src_file, n2.file_path as tgt_file
    FROM edges e
    JOIN nodes n1 ON e.source_qualified = n1.qualified_name
    JOIN nodes n2 ON e.target_qualified = n2.qualified_name
    WHERE n1.language = 'rust' AND n2.language = 'rust'
    AND n1.file_path != n2.file_path
    AND e.kind = 'CALLS'
    AND n1.file_path LIKE '%\\src\\%'
    AND n2.file_path LIKE '%\\src\\%'
    LIMIT 50
""")
count = 0
for r in cur.fetchall():
    src_short = r['src_file'].replace('E:\\vmtest\\kerneltest1\\', '')
    tgt_short = r['tgt_file'].replace('E:\\vmtest\\kerneltest1\\', '')
    src_fn = r['source_qualified'].split('::')[-1]
    tgt_fn = r['target_qualified'].split('::')[-1]
    print(f"  {src_fn} -> {tgt_fn}")
    print(f"    {src_short} -> {tgt_short}")
    count += 1
print(f"\n  Total cross-file CALLS: {count}")

conn.close()
