import sqlite3

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 8. LARGE FUNCTIONS (>= 30 lines)
# ======================================================================
print("=" * 80)
print("SECTION 8: LARGE FUNCTIONS (>= 30 lines)")
print("=" * 80)

cur.execute("""
    SELECT n.id, n.qualified_name, n.kind, n.file_path, n.language,
           n.line_start, n.line_end, (n.line_end - n.line_start + 1) as line_count,
           n.signature,
           (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as out_edges,
           (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as in_edges
    FROM nodes n
    WHERE n.kind = 'Function'
    AND (n.line_end - n.line_start + 1) >= 30
    ORDER BY (n.line_end - n.line_start + 1) DESC
    LIMIT 50
""")
for r in cur.fetchall():
    rel_path = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    sig = r['signature'][:100] if r['signature'] else 'N/A'
    print(f"\n  {r['qualified_name']}")
    print(f"    File: {rel_path}")
    print(f"    Lines: {r['line_start']}-{r['line_end']} ({r['line_count']} lines)")
    print(f"    Language: {r['language']}, Out-edges: {r['out_edges']}, In-edges: {r['in_edges']}")
    print(f"    Signature: {sig}")

# Size statistics
print("\n--- Function Size Distribution ---")
cur.execute("""
    SELECT 
        CASE 
            WHEN (line_end - line_start + 1) < 10 THEN '1-9'
            WHEN (line_end - line_start + 1) < 30 THEN '10-29'
            WHEN (line_end - line_start + 1) < 50 THEN '30-49'
            WHEN (line_end - line_start + 1) < 100 THEN '50-99'
            WHEN (line_end - line_start + 1) < 200 THEN '100-199'
            ELSE '200+'
        END as size_bucket,
        COUNT(*) as cnt
    FROM nodes
    WHERE kind = 'Function'
    GROUP BY size_bucket
    ORDER BY MIN(line_end - line_start + 1)
""")
for r in cur.fetchall():
    print(f"  {r['size_bucket']} lines: {r['cnt']} functions")

conn.close()
