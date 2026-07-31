import sqlite3

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# Additional: Top Risk Nodes in src/ (kernel code)
# ======================================================================
print("=" * 80)
print("SECTION 8b: RISK INDEX - Top Risky Rust Kernel Nodes")
print("=" * 80)

cur.execute("""
    SELECT ri.qualified_name, ri.risk_score, ri.caller_count, ri.test_coverage, ri.security_relevant,
           n.file_path, n.language, n.kind, n.line_start, n.line_end
    FROM risk_index ri
    JOIN nodes n ON ri.node_id = n.id
    WHERE n.language = 'rust' AND n.file_path LIKE '%/src/%'
    ORDER BY ri.risk_score DESC
    LIMIT 30
""")
for r in cur.fetchall():
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    print(f"  {r['qualified_name']} (risk: {r['risk_score']:.2f}, callers: {r['caller_count']}, test: {r['test_coverage']}, security: {r['security_relevant']})")
    print(f"    {rel}:{r['line_start']}-{r['line_end']}")

# ======================================================================
# Additional: Top Risk Nodes in src/userspace
# ======================================================================
print("\n--- Risk Index - Top Risky Userspace Nodes ---")
cur.execute("""
    SELECT ri.qualified_name, ri.risk_score, ri.caller_count, ri.test_coverage, ri.security_relevant,
           n.file_path, n.language, n.kind
    FROM risk_index ri
    JOIN nodes n ON ri.node_id = n.id
    WHERE n.language IN ('rust', 'python', 'bash') AND (n.file_path LIKE '%userspace%' OR n.file_path NOT LIKE '%limine%')
    ORDER BY ri.risk_score DESC
    LIMIT 15
""")
for r in cur.fetchall():
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    print(f"  {r['qualified_name']} (risk: {r['risk_score']:.2f}, callers: {r['caller_count']}, test: {r['test_coverage']})")
    print(f"    {rel}")

# ======================================================================
# Additional: File-level edge summary for src/ 
# ======================================================================
print("\n" + "=" * 80)
print("SECTION 8c: SOURCE FILE DEPENDENCY MATRIX (src/)")
print("=" * 80)

cur.execute("""
    SELECT n1.file_path as src, n2.file_path as tgt, COUNT(*) as call_count
    FROM edges e
    JOIN nodes n1 ON e.source_qualified = n1.qualified_name
    JOIN nodes n2 ON e.target_qualified = n2.qualified_name
    WHERE e.kind = 'CALLS'
    AND n1.language = 'rust' AND n2.language = 'rust'
    AND n1.file_path != n2.file_path
    AND n1.file_path LIKE '%/src/%' AND n2.file_path LIKE '%/src/%'
    GROUP BY n1.file_path, n2.file_path
    ORDER BY call_count DESC
    LIMIT 20
""")
for r in cur.fetchall():
    s = r['src'].replace('E:\\vmtest\\kerneltest1\\', '')
    t = r['tgt'].replace('E:\\vmtest\\kerneltest1\\', '')
    print(f"  {s} -> {t}: {r['call_count']} calls")

# ======================================================================
# Additional: TESTED_BY coverage analysis
# ======================================================================
print("\n" + "=" * 80)
print("SECTION 8d: TEST COVERAGE ANALYSIS")
print("=" * 80)

cur.execute("""
    SELECT n.file_path, n.language, COUNT(*) as tested_count
    FROM edges e
    JOIN nodes n ON e.source_qualified = n.qualified_name OR e.target_qualified = n.qualified_name
    WHERE e.kind = 'TESTED_BY'
    GROUP BY n.file_path, n.language
    ORDER BY tested_count DESC
    LIMIT 20
""")
print("--- Files with Most Test Relationships ---")
for r in cur.fetchall():
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    print(f"  {rel} ({r['language']}): {r['tested_count']} test relationships")

conn.close()
