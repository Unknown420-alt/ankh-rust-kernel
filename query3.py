import sqlite3
import json

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 3. HUB NODES (most connected)
# ======================================================================
print("=" * 80)
print("SECTION 3: HUB NODES (Top 20 Most Connected)")
print("=" * 80)

cur.execute("""
    SELECT n.id, n.qualified_name, n.kind, n.file_path, n.language,
           (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as out_degree,
           (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as in_degree,
           (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name OR target_qualified = n.qualified_name) as total_degree
    FROM nodes n
    ORDER BY total_degree DESC
    LIMIT 20
""")
for r in cur.fetchall():
    print(f"\n  {r['qualified_name']}")
    print(f"    Kind: {r['kind']}, Language: {r['language']}")
    print(f"    File: {r['file_path']}")
    print(f"    Out-degree: {r['out_degree']}, In-degree: {r['in_degree']}, Total: {r['total_degree']}")

conn.close()
