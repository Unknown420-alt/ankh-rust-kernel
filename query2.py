import sqlite3
import json

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 2. EXECUTION FLOWS (sorted by criticality)
# ======================================================================
print("=" * 80)
print("SECTION 2: EXECUTION FLOWS (sorted by criticality, top 30)")
print("=" * 80)

cur.execute("""
    SELECT f.id, f.name, f.depth, f.node_count, f.file_count, f.criticality,
           fs.entry_point, fs.critical_path
    FROM flows f
    LEFT JOIN flow_snapshots fs ON f.id = fs.flow_id
    ORDER BY f.criticality DESC
    LIMIT 30
""")
for r in cur.fetchall():
    print(f"\n  Flow #{r['id']}: {r['name']}")
    print(f"    Depth: {r['depth']}, Nodes: {r['node_count']}, Files: {r['file_count']}, Criticality: {r['criticality']}")
    print(f"    Entry Point: {r['entry_point']}")
    if r['critical_path']:
        print(f"    Critical Path: {r['critical_path'][:200]}")

# Flow statistics
cur.execute("SELECT COUNT(*) as cnt, AVG(criticality) as avg_crit, MAX(criticality) as max_crit FROM flows")
r = cur.fetchone()
print(f"\n--- Flow Stats: {r['cnt']} flows, avg criticality: {r['avg_crit']:.4f}, max: {r['max_crit']:.4f} ---")

cur.execute("SELECT AVG(depth) as avg_depth, AVG(node_count) as avg_nodes, AVG(file_count) as avg_files FROM flows")
r = cur.fetchone()
print(f"--- Avg depth: {r['avg_depth']:.1f}, Avg nodes: {r['avg_nodes']:.1f}, Avg files: {r['avg_files']:.1f} ---")

conn.close()
