import sqlite3

db_path = r"E:\vmtest\kerneltest1\.code-review-graph\graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

# ======================================================================
# 7. COMMUNITIES
# ======================================================================
print("=" * 80)
print("SECTION 7: CODE COMMUNITIES")
print("=" * 80)

cur.execute("""
    SELECT c.id, c.name, c.level, c.parent_id, c.cohesion, c.size, c.dominant_language, c.description
    FROM communities c
    ORDER BY c.level, c.size DESC
""")
for r in cur.fetchall():
    print(f"\n  Community #{r['id']}: {r['name']}")
    print(f"    Level: {r['level']}, Parent: {r['parent_id']}, Size: {r['size']}, Cohesion: {r['cohesion']:.4f}")
    print(f"    Language: {r['dominant_language']}, Description: {r['description']}")

# Community summaries
print("\n--- Community Summaries ---")
cur.execute("""
    SELECT cs.community_id, cs.name, cs.purpose, cs.key_symbols, cs.risk, cs.size, cs.dominant_language
    FROM community_summaries cs
    ORDER BY cs.size DESC
""")
for r in cur.fetchall():
    print(f"\n  #{r['community_id']}: {r['name']}")
    print(f"    Purpose: {r['purpose']}")
    print(f"    Key Symbols: {r['key_symbols']}")
    print(f"    Risk: {r['risk']}")
    print(f"    Size: {r['size']}, Language: {r['dominant_language']}")

conn.close()
