import sqlite3
import json

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 4. BRIDGE NODES (chokepoints / betweenness)
# ======================================================================
print("=" * 80)
print("SECTION 4: BRIDGE NODES / CHOKEPOINTS (Top 20)")
print("=" * 80)

# Bridge nodes = high in-degree AND high out-degree (things many depend on, that also call many things)
cur.execute("""
    SELECT n.id, n.qualified_name, n.kind, n.file_path, n.language,
           (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as out_degree,
           (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as in_degree,
           (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name OR target_qualified = n.qualified_name) as total_degree,
           MIN((SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name),
               (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name)) as min_degree
    FROM nodes n
    WHERE n.kind = 'Function'
    ORDER BY min_degree DESC, total_degree DESC
    LIMIT 20
""")
for r in cur.fetchall():
    print(f"\n  {r['qualified_name']}")
    print(f"    Language: {r['language']}, File: {r['file_path']}")
    print(f"    Out: {r['out_degree']}, In: {r['in_degree']}, Total: {r['total_degree']}, Min(in,out): {r['min_degree']}")

# Also look for files that bridge different modules/languages
print("\n--- Cross-language Bridge Files ---")
cur.execute("""
    SELECT n.file_path, n.language, 
           COUNT(DISTINCT n2.language) as connected_languages
    FROM edges e
    JOIN nodes n ON e.source_qualified = n.qualified_name OR e.target_qualified = n.qualified_name
    JOIN nodes n2 ON (e.source_qualified = n2.qualified_name OR e.target_qualified = n2.qualified_name)
    WHERE n.file_path LIKE '%src/%'
    GROUP BY n.file_path, n.language
    HAVING connected_languages > 1
    ORDER BY connected_languages DESC
    LIMIT 10
""")
print("Files connected to multiple languages:")
for r in cur.fetchall():
    print(f"  {r['file_path']} ({r['language']}) -> bridges {r['connected_languages']} languages")

conn.close()
