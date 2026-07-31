import sqlite3
import json

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 5. KNOWLEDGE GAPS
# ======================================================================
print("=" * 80)
print("SECTION 5: KNOWLEDGE GAPS")
print("=" * 80)

# Functions with no callers (potential dead code or entry points)
print("\n--- Orphan Functions (no callers, no callees) ---")
cur.execute("""
    SELECT n.qualified_name, n.file_path, n.language, n.line_start
    FROM nodes n
    WHERE n.kind = 'Function'
    AND NOT EXISTS (SELECT 1 FROM edges WHERE target_qualified = n.qualified_name)
    AND NOT EXISTS (SELECT 1 FROM edges WHERE source_qualified = n.qualified_name)
    AND n.language IN ('rust', 'c')
    LIMIT 30
""")
orphans = cur.fetchall()
print(f"  Found {len(orphans)} orphan functions (showing up to 30):")
for r in orphans:
    print(f"    {r['qualified_name']} @ {r['file_path']}:{r['line_start']}")

# Files with no edges (isolated)
print("\n--- Isolated Files (no edges at all) ---")
cur.execute("""
    SELECT n.file_path, n.language
    FROM nodes n
    WHERE n.kind = 'File'
    AND NOT EXISTS (SELECT 1 FROM edges WHERE source_qualified = n.file_path OR target_qualified = n.file_path)
    LIMIT 20
""")
isolated = cur.fetchall()
print(f"  Found {len(isolated)} isolated files (showing up to 20):")
for r in isolated:
    print(f"    {r['file_path']} ({r['language']})")

# Functions with no test coverage
print("\n--- Functions Without Test Coverage (top 20 by risk) ---")
cur.execute("""
    SELECT n.qualified_name, n.file_path, n.language, r.risk_score
    FROM risk_index r
    JOIN nodes n ON r.node_id = n.id
    WHERE r.test_coverage = 'none' OR r.test_coverage = 'low'
    AND n.language = 'rust'
    ORDER BY r.risk_score DESC
    LIMIT 20
""")
for r in cur.fetchall():
    print(f"  {r['qualified_name']} (risk: {r['risk_score']:.2f}) @ {r['file_path']}")

# Test coverage summary
print("\n--- Test Coverage Summary ---")
cur.execute("""
    SELECT test_coverage, COUNT(*) as cnt
    FROM risk_index
    GROUP BY test_coverage
    ORDER BY cnt DESC
""")
for r in cur.fetchall():
    print(f"  {r['test_coverage']}: {r['cnt']} nodes")

# Security-relevant nodes
print("\n--- Security-Relevant Nodes ---")
cur.execute("""
    SELECT n.qualified_name, n.file_path, n.language, r.risk_score
    FROM risk_index r
    JOIN nodes n ON r.node_id = n.id
    WHERE r.security_relevant = 1
    ORDER BY r.risk_score DESC
    LIMIT 20
""")
for r in cur.fetchall():
    print(f"  {r['qualified_name']} (risk: {r['risk_score']:.2f}) @ {r['file_path']}")

conn.close()
