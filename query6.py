import sqlite3
import json

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 6. SURPRISING CONNECTIONS
# ======================================================================
print("=" * 80)
print("SECTION 6: SURPRISING CONNECTIONS (Top 20)")
print("=" * 80)

# Cross-language edges
print("\n--- Cross-Language Edges ---")
cur.execute("""
    SELECT e.source_qualified, e.target_qualified, e.kind, e.file_path,
           n1.language as source_lang, n2.language as target_lang
    FROM edges e
    JOIN nodes n1 ON e.source_qualified = n1.qualified_name
    JOIN nodes n2 ON e.target_qualified = n2.qualified_name
    WHERE n1.language != n2.language
    LIMIT 30
""")
for r in cur.fetchall():
    print(f"  [{r['source_lang']}]->[{r['target_lang']}] {r['source_qualified']} --({r['kind']})-> {r['target_qualified']}")
    print(f"    via: {r['file_path']}")

# Unusual edge kinds
print("\n--- Edge Kinds Distribution ---")
cur.execute("SELECT kind, confidence_tier, COUNT(*) as cnt FROM edges GROUP BY kind, confidence_tier ORDER BY cnt DESC")
for r in cur.fetchall():
    print(f"  {r['kind']} [{r['confidence_tier']}]: {r['cnt']}")

# High confidence surprising edges (references)
print("\n--- REFERENCES Edges (non-call dependencies) ---")
cur.execute("""
    SELECT e.source_qualified, e.target_qualified, e.file_path, e.confidence
    FROM edges e
    WHERE e.kind = 'REFERENCES'
    ORDER BY e.confidence DESC
    LIMIT 20
""")
for r in cur.fetchall():
    print(f"  {r['source_qualified']} -> {r['target_qualified']} (conf: {r['confidence']:.2f})")
    print(f"    via: {r['file_path']}")

# IMPLEMENTS edges
print("\n--- IMPLEMENTS Edges ---")
cur.execute("""
    SELECT e.source_qualified, e.target_qualified, e.file_path
    FROM edges e
    WHERE e.kind = 'IMPLEMENTS'
""")
for r in cur.fetchall():
    print(f"  {r['source_qualified']} implements {r['target_qualified']}")
    print(f"    via: {r['file_path']}")

# INHERITS edges
print("\n--- INHERITS Edges ---")
cur.execute("""
    SELECT e.source_qualified, e.target_qualified, e.file_path
    FROM edges e
    WHERE e.kind = 'INHERITS'
""")
for r in cur.fetchall():
    print(f"  {r['source_qualified']} inherits {r['target_qualified']}")
    print(f"    via: {r['file_path']}")

# Long-range connections (source and target in very different files)
print("\n--- Long-Range Cross-File Connections (top 20 most distant) ---")
cur.execute("""
    SELECT e.source_qualified, e.target_qualified, e.kind, e.file_path,
           n1.file_path as src_file, n2.file_path as tgt_file
    FROM edges e
    JOIN nodes n1 ON e.source_qualified = n1.qualified_name
    JOIN nodes n2 ON e.target_qualified = n2.qualified_name
    WHERE n1.file_path != n2.file_path
    AND n1.language = 'rust' AND n2.language = 'rust'
    AND (n1.file_path LIKE '%src/kernel%' AND n2.file_path LIKE '%src/arch%')
       OR (n1.file_path LIKE '%src/arch%' AND n2.file_path LIKE '%src/kernel%')
       OR (n1.file_path LIKE '%src/userspace%' AND n2.file_path LIKE '%src/kernel%')
       OR (n1.file_path LIKE '%src/kernel%' AND n2.file_path LIKE '%src/userspace%')
    LIMIT 20
""")
for r in cur.fetchall():
    print(f"  {r['source_qualified']} -> {r['target_qualified']}")
    print(f"    Edge: {r['kind']}, via: {r['file_path']}")

conn.close()
