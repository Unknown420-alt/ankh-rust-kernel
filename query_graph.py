import sqlite3
import json
import sys

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
cur = conn.cursor()

# List all tables and row counts
cur.execute("SELECT name FROM sqlite_master WHERE type='table'")
tables = [r[0] for r in cur.fetchall()]
print("=== TABLES ===")
for t in tables:
    cur.execute(f"SELECT COUNT(*) FROM [{t}]")
    print(f"  {t}: {cur.fetchone()[0]} rows")
    cur.execute(f"PRAGMA table_info([{t}])")
    cols = cur.fetchall()
    for c in cols:
        print(f"    - {c[1]} ({c[2]})")

conn.close()
