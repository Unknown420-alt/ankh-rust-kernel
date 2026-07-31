import sqlite3
import os

db_path = "E:/vmtest/kerneltest1/.code-review-graph/graph.db"
conn = sqlite3.connect(db_path)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

L = []
def w(s=""):
    L.append(s)

def R(p):
    return p.replace("E:\\vmtest\\kerneltest1\\", "") if p else "N/A"

def S(s, n=45):
    return ("..." + s[-(n-3):]) if len(s) > n else s

def N(nm):
    v = nm.replace("E:\\vmtest\\kerneltest1\\", "") if nm else "N/A"
    return S(v)

w("# FULL CODEBASE ANALYSIS REPORT")
w("")
w("**Generated:** 2026-07-25")
w("**Graph Database:** .code-review-graph/graph.db")
w("**Schema Version:** 9 | **Git Branch:** master")
w("**Last Updated:** 2026-07-25T06:11:49")
w("")
w("---")
w("")
w("## EXECUTIVE SUMMARY")
w("")
w("Comprehensive codebase analysis of the ANKH Kernel project - a capability-based x86_64 OS kernel in Rust (no_std), with TeraX AI terminal UI, boot tooling, and Limine bootloader.")
w("")
w("| Metric | Value |")
w("|--------|-------|")
w("| Total Files | 635 |")
w("| Total Nodes | 6,153 |")
w("| Total Edges | 35,401 |")
w("| Functions | 3,743 |")
w("| Classes | 1,739 |")
w("| Tests | 36 |")
w("| Execution Flows | 796 |")
w("| Communities | 36 |")
w("")
w("### Language Breakdown")
w("")
w("| Language | Nodes | Files |")
w("|----------|-------|-------|")
cur.execute("SELECT language, COUNT(*) as cnt FROM nodes GROUP BY language ORDER BY cnt DESC")
nc = dict(cur.fetchall())
cur.execute("SELECT language, COUNT(DISTINCT file_path) as files FROM nodes GROUP BY language ORDER BY files DESC")
fc = dict(cur.fetchall())
for lang in nc:
    w("| %s | %d | %d |" % (lang, nc[lang], fc.get(lang, 0)))
w("")
w("### Edge Breakdown")
w("")
w("| Edge Kind | Count |")
w("|-----------|-------|")
cur.execute("SELECT kind, COUNT(*) as cnt FROM edges GROUP BY kind ORDER BY cnt DESC")
for r in cur.fetchall():
    w("| %s | %d |" % (r[0], r[1]))
w("")
w("---")
w("")

# SECTION 1
w("## 1. ARCHITECTURE OVERVIEW")
w("")
w("### High-Level Architecture")
w("")
w("Three major subsystems:")
w("")
w("1. **ANKH Kernel** (src/) - Bare-metal x86_64 OS kernel in Rust")
w("   - src/arch/ - GDT, IDT, paging, context switching, boot")
w("   - src/kernel/ - Scheduler, syscalls, networking, GPU, memory, filesystem")
w("   - src/userspace/ - User-mode shell and applications")
w("   - src/lib_no_std/ - Allocators, collections, sync primitives")
w("")
w("2. **Limine Bootloader** (limine-10.8.2/) - Boot protocol in C")
w("   - Multiboot1/2, Limine, Linux boot protocols")
w("   - EFI support, decompressor, flanterm terminal")
w("")
w("3. **TeraX AI Terminal** (terax-ai-main/) - Desktop AI terminal")
w("   - React/TypeScript frontend (TSX)")
w("   - Tauri/Rust backend (shell, PTY, secrets)")
w("   - AI tool execution, chat sessions, agents")
w("")
w("### Node Kind Distribution")
w("")
cur.execute("SELECT kind, COUNT(*) as cnt FROM nodes GROUP BY kind ORDER BY cnt DESC")
for r in cur.fetchall():
    w("- %s: %d" % (r[0], r[1]))
w("")
w("---")
w("")

# SECTION 2
w("## 2. EXECUTION FLOWS")
w("")
cur.execute("SELECT COUNT(*), AVG(criticality), MAX(criticality), AVG(depth), AVG(node_count), AVG(file_count) FROM flows")
fs = cur.fetchone()
w("**Total Flows:** %d | **Avg Criticality:** %.4f | **Max Criticality:** %.4f" % (fs[0], fs[1], fs[2]))
w("**Avg Depth:** %.1f | **Avg Nodes/Flow:** %.1f | **Avg Files/Flow:** %.1f" % (fs[3], fs[4], fs[5]))
w("")
w("### Top 30 Most Critical Flows")
w("")
cur.execute("SELECT f.id, f.name, f.depth, f.node_count, f.file_count, f.criticality, fs.entry_point FROM flows f LEFT JOIN flow_snapshots fs ON f.id = fs.flow_id ORDER BY f.criticality DESC LIMIT 30")
for r in cur.fetchall():
    ep = R(r[6]) if r[6] else "N/A"
    ep = S(ep, 60)
    w("- Flow #%d: **%s**" % (r[0], r[1]))
    w("  Criticality: %.4f | Depth: %d | Nodes: %d | Files: %d" % (r[5], r[2], r[3], r[4]))
    w("  Entry: `%s`" % ep)
w("")
w("### Critical Findings")
w("")
w("- **Shell dominates:** Shell.run, handle_command, handle_pipe span 25-28 files, 200-300 nodes")
w("- **Syscall shim fan-out:** All shim_* functions share criticality 0.7137, reach 191 nodes/24 files")
w("- **Network stack:** tcp_connect and dns_resolve touch 194-195 nodes across 24 files")
w("- **AI shell:** run_shell in ai_shell.rs is a 6-depth flow with 57 nodes")
w("")
w("---")
w("")

# SECTION 3
w("## 3. HUB NODES (Architectural Hotspots)")
w("")
w("Top 20 most connected nodes:")
w("")
cur.execute("""
    SELECT n.qualified_name, n.kind, n.file_path, n.language,
        (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as od,
        (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as id2,
        (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name OR target_qualified = n.qualified_name) as td
    FROM nodes n ORDER BY td DESC LIMIT 20
""")
for i, r in enumerate(cur.fetchall(), 1):
    nm = S(N(r[0]), 55)
    rel = S(R(r[2]), 45)
    w("%d. **%s** (%s, %s)" % (i, nm, r[3], r[1]))
    w("   Out: %d, In: %d, Total: %d" % (r[4], r[5], r[6]))
    w("   File: `%s`" % rel)
w("")
w("### Critical Kernel Hub Nodes")
w("")
w("| Node | Total | Why Critical |")
w("|------|-------|-------------|")
w("| early_print | 628 | Called by virtually every component; 572 callers |")
w("| Color.rgb | 587 | All GUI/drawing code depends on it |")
w("| Shell.handle_command | 227 | Command dispatch hub, 224 outgoing calls |")
w("| syscall_handler | 225 | Central syscall dispatch, 178 out / 47 in |")
w("| Shell.println | 236 | 230 callers across userspace |")
w("")
w("---")
w("")

# SECTION 4
w("## 4. BRIDGE NODES (Chokepoints)")
w("")
w("Top 20 bridge nodes (high in-degree AND out-degree):")
w("")
cur.execute("""
    SELECT n.qualified_name, n.file_path, n.language,
        (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as od,
        (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as id2,
        MIN((SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name),
            (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name)) as md
    FROM nodes n WHERE n.kind = 'Function'
    ORDER BY md DESC LIMIT 20
""")
for i, r in enumerate(cur.fetchall(), 1):
    nm = S(N(r[0]), 40)
    rel = S(R(r[1]), 40)
    w("%d. **%s** (%s)" % (i, nm, r[2]))
    w("   Out: %d, In: %d, Min(in,out): %d | `%s`" % (r[3], r[4], r[5], rel))
w("")
w("### Critical Chokepoints")
w("")
w("1. **AiBatchScheduler** dominates: 6 of top 17 bridge nodes in scheduler_ai.rs")
w("2. **early_print** chokepoint: 572 callers; serial I/O bug blinds entire kernel")
w("3. **syscall_handler** bridges kernel/userspace: sole gateway, 178 outgoing calls")
w("4. **Heap allocators:** kmalloc/kfree are bottleneck nodes for all dynamic allocation")
w("5. **GPU framebuffer:** set_pixel bridges compositor to hardware framebuffer")
w("")
w("---")
w("")

# SECTION 5
w("## 5. KNOWLEDGE GAPS")
w("")
w("### 5.1 Test Coverage Crisis")
w("")
cur.execute("SELECT test_coverage, COUNT(*) FROM risk_index GROUP BY test_coverage ORDER BY COUNT(*) DESC")
cov = dict(cur.fetchall())
total = sum(cov.values())
tested = cov.get("tested", 0)
pct = (tested / total * 100) if total > 0 else 0
w("- **Untested:** %d nodes" % cov.get("untested", 0))
w("- **Tested:** %d nodes" % tested)
w("- **Coverage Ratio: %.2f%%**" % pct)
w("")
w("**CRITICAL: %.2f%% of the codebase is UNTESTED.** Only %d out of %d nodes have test relationships." % (100-pct, tested, total))
w("")
w("### 5.2 Test Distribution by File")
w("")
cur.execute("""
    SELECT n.file_path, n.language, COUNT(*) as cnt
    FROM edges e JOIN nodes n ON e.source_qualified = n.qualified_name OR e.target_qualified = n.qualified_name
    WHERE e.kind = 'TESTED_BY'
    GROUP BY n.file_path, n.language ORDER BY cnt DESC LIMIT 15
""")
for r in cur.fetchall():
    w("- `%s` (%s): %d test relationships" % (R(r[0]), r[1], r[2]))
w("")
w("### 5.3 High-Risk Untested Kernel Nodes")
w("")
w("| Node | Risk | Callers | File |")
w("|------|------|---------|------|")
cur.execute("""
    SELECT ri.qualified_name, ri.risk_score, ri.caller_count, n.file_path
    FROM risk_index ri JOIN nodes n ON ri.node_id = n.id
    WHERE n.language = 'rust' AND n.file_path LIKE '%%/src/%%'
    ORDER BY ri.risk_score DESC LIMIT 15
""")
for r in cur.fetchall():
    w("| %s | %.2f | %d | `%s` |" % (S(N(r[0]), 45), r[1], r[2], R(r[3])))
w("")
w("### 5.4 Security-Relevant Nodes")
w("")
cur.execute("""
    SELECT ri.qualified_name, ri.risk_score, n.file_path
    FROM risk_index ri JOIN nodes n ON ri.node_id = n.id
    WHERE ri.security_relevant = 1 ORDER BY ri.risk_score DESC LIMIT 10
""")
for r in cur.fetchall():
    w("- %s (risk: %.2f) @ `%s`" % (S(N(r[0]), 50), r[1], R(r[2])))
w("")
w("### 5.5 Isolated Files")
w("")
cur.execute("""
    SELECT n.file_path, n.language FROM nodes n
    WHERE n.kind = 'File'
    AND NOT EXISTS (SELECT 1 FROM edges WHERE source_qualified = n.file_path OR target_qualified = n.file_path)
    LIMIT 20
""")
isolated = cur.fetchall()
w("%d files have zero graph edges:" % len(isolated))
for r in isolated:
    w("- `%s` (%s)" % (R(r[0]), r[1]))
w("")
w("---")
w("")

# SECTION 6
w("## 6. SURPRISING CONNECTIONS")
w("")
w("### 6.1 Cross-Language Edges")
w("")
cur.execute("""
    SELECT n1.language, n2.language, COUNT(*)
    FROM edges e
    JOIN nodes n1 ON e.source_qualified = n1.qualified_name
    JOIN nodes n2 ON e.target_qualified = n2.qualified_name
    WHERE n1.language != n2.language
    GROUP BY n1.language, n2.language ORDER BY COUNT(*) DESC
""")
cross = cur.fetchall()
if cross:
    for r in cross:
        w("- %s -> %s: %d edges" % (r[0], r[1], r[2]))
else:
    w("No cross-language edges at function level.")
w("")
w("### 6.2 IMPLEMENTS Edges (Trait Implementations)")
w("")
cur.execute("SELECT e.source_qualified, e.target_qualified, e.file_path FROM edges e WHERE e.kind = 'IMPLEMENTS'")
for r in cur.fetchall():
    src = N(r[0]).split("::")[-1]
    tgt = N(r[1]).split("::")[-1]
    w("- `%s` implements `%s` @ `%s`" % (src, tgt, S(R(r[2]), 50)))
w("")
w("### 6.3 INHERITS Edges")
w("")
cur.execute("SELECT e.source_qualified, e.target_qualified FROM edges e WHERE e.kind = 'INHERITS'")
for r in cur.fetchall():
    w("- `%s` inherits `%s`" % (N(r[0]), N(r[1])))
w("")
w("### 6.4 Kernel Cross-Module Calls (Top 20)")
w("")
cur.execute("""
    SELECT n1.file_path, n2.file_path, COUNT(*) as c
    FROM edges e
    JOIN nodes n1 ON e.source_qualified = n1.qualified_name
    JOIN nodes n2 ON e.target_qualified = n2.qualified_name
    WHERE e.kind = 'CALLS' AND n1.language = 'rust' AND n2.language = 'rust'
    AND n1.file_path != n2.file_path
    AND n1.file_path LIKE '%%/src/%%' AND n2.file_path LIKE '%%/src/%%'
    GROUP BY n1.file_path, n2.file_path ORDER BY c DESC LIMIT 20
""")
for r in cur.fetchall():
    w("- `%s` -> `%s`: %d calls" % (S(R(r[0]), 40), S(R(r[1]), 40), r[2]))
w("")
w("---")
w("")

# SECTION 7
w("## 7. COMMUNITIES")
w("")
cur.execute("SELECT COUNT(*) FROM communities")
w("**Total Communities:** %d" % cur.fetchone()[0])
w("")
w("### All Communities (by size)")
w("")
cur.execute("""
    SELECT c.id, c.name, c.cohesion, c.size, c.dominant_language, cs.key_symbols
    FROM communities c
    LEFT JOIN community_summaries cs ON c.id = cs.community_id
    WHERE c.size > 1 ORDER BY c.size DESC
""")
for r in cur.fetchall():
    ks = r[5] or "N/A"
    ks = S(ks, 65)
    w("- **#%d: %s** (size: %d, cohesion: %.4f, lang: %s)" % (r[0], r[1], r[3], r[2], r[4]))
    w("  Key symbols: %s" % ks)
w("")
w("### Community Analysis")
w("")
w("1. **Three dominant communities** account for ~92%% of all nodes:")
w("   - **efi-efi** (Limine, C, 2,485 nodes) - low cohesion (0.18)")
w("   - **kernel-stub** (src/, Rust, 2,195 nodes) - moderate cohesion (0.47)")
w("   - **ui-context** (TeraX, TSX, 684 nodes) - low cohesion (0.20)")
w("2. **Kernel has highest cohesion** (0.4690) among major communities")
w("3. **33 smaller communities** are standalone Python/Bash utilities - tooling sprawl")
w("")
w("---")
w("")

# SECTION 8
w("## 8. LARGE FUNCTIONS")
w("")
w("### Function Size Distribution")
w("")
cur.execute("""
    SELECT CASE
        WHEN (line_end - line_start + 1) < 10 THEN '1-9'
        WHEN (line_end - line_start + 1) < 30 THEN '10-29'
        WHEN (line_end - line_start + 1) < 50 THEN '30-49'
        WHEN (line_end - line_start + 1) < 100 THEN '50-99'
        WHEN (line_end - line_start + 1) < 200 THEN '100-199'
        ELSE '200+'
    END as bucket, COUNT(*) as cnt
    FROM nodes WHERE kind = 'Function'
    GROUP BY bucket ORDER BY MIN(line_end - line_start + 1)
""")
for r in cur.fetchall():
    w("- %s lines: %d functions" % (r[0], r[1]))
w("")
w("### Top 30 Largest Functions")
w("")
cur.execute("""
    SELECT n.qualified_name, n.file_path, n.language,
        (n.line_end - n.line_start + 1) as lc,
        (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as od,
        (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as id2
    FROM nodes n WHERE n.kind = 'Function' AND (n.line_end - n.line_start + 1) >= 30
    ORDER BY (n.line_end - n.line_start + 1) DESC LIMIT 30
""")
for i, r in enumerate(cur.fetchall(), 1):
    nm = S(N(r[0]), 40)
    rel = S(R(r[1]), 40)
    w("%d. **%s** (%d lines, %s)" % (i, nm, r[3], r[2]))
    w("   Out: %d, In: %d | `%s`" % (r[4], r[5], rel))
w("")
w("### Oversized Function Analysis")
w("")
w("1. **syscall_handler** (423 lines, 178 out): Largest Rust function; massive dispatch switch. Decompose into per-syscall handlers.")
w("2. **Shell.handle_command** (393 lines, 224 out): Monolithic match statement. Extract each command into separate module.")
w("3. **kernel_main** (304 lines, 136 out): Decompose into named initialization phases.")
w("4. **isr_dispatch** (286 lines, 116 out): Split by interrupt vector for maintainability.")
w("5. **do_fork** (203 lines, 62 out): Complex but manageable; deep dependency on memory/scheduler/context.")
w("")
w("---")
w("")

# CRITICAL FINDINGS
w("## CRITICAL ARCHITECTURAL FINDINGS")
w("")
w("### 1. TEST COVERAGE EMERGENCY")
w("- **%.2f%% of the codebase is UNTESTED** (%d untested vs %d tested)" % (100-pct, cov.get("untested", 0), tested))
w("- Security-critical functions (find_secret, find_session) have risk score 0.85 with zero tests")
w("- Only scheduler_ai.rs (313 test relationships) has meaningful coverage")
w("")
w("### 2. GOD FUNCTIONS")
w("- 675 functions exceed 30 lines (18%% of all functions)")
w("- 32 functions exceed 200 lines")
w("- syscall_handler (423), handle_command (393), kernel_main (304) most concerning")
w("")
w("### 3. SINGLE POINTS OF FAILURE")
w("- early_print called by 572 functions - serial I/O bug blinds entire kernel")
w("- syscall_handler sole kernel/userspace gateway (178 outgoing calls)")
w("- kmalloc/kfree only heap allocators, no fallback")
w("")
w("### 4. SCHEDULER COMPLEXITY")
w("- AiBatchScheduler accounts for 6 of top 17 bridge nodes")
w("- Tight gang scheduling coupling could propagate failures")
w("")
w("### 5. TOOLING SPRAWL")
w("- 33 of 36 communities are small Python/Bash utilities (2-26 nodes)")
w("- ~93 Python files at root serve as one-off scripts")
w("- Consider consolidating into tools/ or scripts/")
w("")
w("### 6. THREE-SYSTEM ARCHITECTURE")
w("- Three distinct systems (kernel, bootloader, terminal UI) in one repo")
w("- No cross-system edges - clean boundaries")
w("- Shared patterns (secrets management) could create hidden coupling")
w("")
w("---")
w("")
w("*Report generated by codebase graph analysis against .code-review-graph/graph.db (635 files, 6,153 nodes, 35,401 edges).*")

# Write report
outpath = "E:/vmtest/kerneltest1/docs/compose/reports/full-codebase-analysis.md"
os.makedirs(os.path.dirname(outpath), exist_ok=True)
with open(outpath, "w", encoding="utf-8") as f:
    f.write("\n".join(L))
print("Report written: %s" % outpath)
print("Lines: %d, Size: %d bytes" % (len(L), os.path.getsize(outpath)))
conn.close()