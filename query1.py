import sqlite3
import json

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 1. ARCHITECTURE OVERVIEW
# ======================================================================
print("=" * 80)
print("SECTION 1: ARCHITECTURE OVERVIEW")
print("=" * 80)

# Metadata
cur.execute("SELECT key, value FROM metadata")
meta = {r['key']: r['value'] for r in cur.fetchall()}
print("\n--- Metadata ---")
for k, v in meta.items():
    print(f"  {k}: {v}")

# Node stats by kind
cur.execute("SELECT kind, COUNT(*) as cnt FROM nodes GROUP BY kind ORDER BY cnt DESC")
print("\n--- Nodes by Kind ---")
for r in cur.fetchall():
    print(f"  {r['kind']}: {r['cnt']}")

# Node stats by language
cur.execute("SELECT language, COUNT(*) as cnt FROM nodes GROUP BY language ORDER BY cnt DESC")
print("\n--- Nodes by Language ---")
for r in cur.fetchall():
    print(f"  {r['language']}: {r['cnt']}")

# Edge stats by kind
cur.execute("SELECT kind, COUNT(*) as cnt FROM edges GROUP BY kind ORDER BY cnt DESC")
print("\n--- Edges by Kind ---")
for r in cur.fetchall():
    print(f"  {r['kind']}: {r['cnt']}")

# File stats
cur.execute("SELECT COUNT(DISTINCT file_path) as file_count FROM nodes")
print(f"\n--- Total Files: {cur.fetchone()['file_count']} ---")

cur.execute("SELECT language, COUNT(DISTINCT file_path) as files FROM nodes GROUP BY language ORDER BY files DESC")
print("\n--- Files by Language ---")
for r in cur.fetchall():
    print(f"  {r['language']}: {r['files']} files")

# Function counts
cur.execute("SELECT COUNT(*) as cnt FROM nodes WHERE kind = 'function'")
print(f"\n--- Total Functions: {cur.fetchone()['cnt']} ---")

cur.execute("SELECT COUNT(*) as cnt FROM nodes WHERE kind = 'struct'")
print(f"--- Total Structs: {cur.fetchone()['cnt']} ---")

cur.execute("SELECT COUNT(*) as cnt FROM nodes WHERE kind = 'trait'")
print(f"--- Total Traits: {cur.fetchone()['cnt']} ---")

cur.execute("SELECT COUNT(*) as cnt FROM nodes WHERE kind = 'impl'")
print(f"--- Total Impl Blocks: {cur.fetchone()['cnt']} ---")

cur.execute("SELECT COUNT(*) as cnt FROM nodes WHERE kind = 'module'")
print(f"--- Total Modules: {cur.fetchone()['cnt']} ---")

cur.execute("SELECT COUNT(*) as cnt FROM nodes WHERE kind = 'macro'")
print(f"--- Total Macros: {cur.fetchone()['cnt']} ---")

cur.execute("SELECT COUNT(*) as cnt FROM nodes WHERE kind = 'enum'")
print(f"--- Total Enums: {cur.fetchone()['cnt']} ---")

conn.close()
