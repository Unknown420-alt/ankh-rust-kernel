import sqlite3, os, sys

db = r"E:/vmtest/kerneltest1/.code-review-graph/graph.db"
conn = sqlite3.connect(db)
conn.row_factory = sqlite3.Row
cur = conn.cursor()

L = []
def w(s=""): L.append(s)

# Header
w("# FULL CODEBASE ANALYSIS REPORT")
w()
w("**Generated:** 2026-07-25  ")
w("**Graph Database:** .code-review-graph/graph.db  ")
w("**Schema Version:** 9  ")
w("**Git Branch:** master  ")
w("**Git HEAD SHA:** a94f71537c44247591705bba401a4547f4bb926d  ")
w("**Last Updated:** 2026-07-25T06:11:49")
w()
w("---")
w()
w("## EXECUTIVE SUMMARY")
w()
w("This is a comprehensive codebase analysis of the **ANKH Kernel** project -- a capability-based x86_64 operating system kernel written in Rust (no_std), with an accompanying AI terminal UI (TeraX), boot tooling, and third-party bootloader (Limine).")
w()
w("| Metric | Value |")
w("|--------|-------|")
w("| **Total Files** | 635 |")
w("| **Total Nodes** | 6,153 |")
w("| **Total Edges** | 35,401 |")
w("| **Functions** | 3,743 |")
w("| **Classes** | 1,739 |")
w("| **Tests** | 36 |")
w("| **Execution Flows** | 796 |")
w("| **Communities** | 36 |")
w()
w("### Language Breakdown")
w()
w("| Language | Nodes | Files |")
w("|----------|-------|-------|")
cur.execute("SELECT language, COUNT(*) as cnt FROM nodes GROUP BY language ORDER BY cnt DESC")
nc = {r['language']: r['cnt'] for r in cur.fetchall()}
cur.execute("SELECT language, COUNT(DISTINCT file_path) as files FROM nodes GROUP BY language ORDER BY files DESC")
fc = {r['language']: r['files'] for r in cur.fetchall()}
for lang in nc:
    w(f"| {lang} | {nc[lang]} | {fc.get(lang, 0)} |")
w()
w("### Edge Breakdown")
w()
w("| Edge Kind | Count |")
w("|-----------|-------|")
cur.execute("SELECT kind, COUNT(*) as cnt FROM edges GROUP BY kind ORDER BY cnt DESC")
for r in cur.fetchall():
    w(f"| {r['kind']} | {r['cnt']} |")
w()
w("---")
w()

# Section 1
w("## 1. ARCHITECTURE OVERVIEW")
w()
w("### High-Level Architecture")
w()
w("The codebase comprises three major subsystems:")
w()
w("1. **ANKH Kernel** (src/) -- Bare-metal x86_64 OS kernel in Rust")
w("   - src/arch/ -- Architecture-specific code (GDT, IDT, paging, context switching, boot)")
w("   - src/kernel/ -- Core OS subsystems (scheduler, syscalls, networking, GPU, memory, filesystem)")
w("   - src/userspace/ -- User-mode shell and applications")
w("   - src/lib_no_std/ -- Utility library (allocators, collections, sync primitives)")
w()
w("2. **Limine Bootloader** (limine-10.8.2/) -- Third-party boot protocol in C")
w("   - Boot protocols: Multiboot1/2, Limine, Linux boot")
w("   - EFI support, decompressor, terminal (flanterm)")
w()
w("3. **TeraX AI Terminal** (	erax-ai-main/) -- Desktop AI terminal application")
w("   - Frontend: React/TypeScript (TSX components)")
w("   - Backend: Tauri (Rust) for shell, PTY, secrets management")
w("   - AI integration: Tool execution, chat sessions, agent management")
w()
w("### Node Kind Distribution")
w()
w("| Kind | Count |")
w("|------|-------|")
cur.execute("SELECT kind, COUNT(*) as cnt FROM nodes GROUP BY kind ORDER BY cnt DESC")
for r in cur.fetchall():
    w(f"| {r['kind']} | {r['cnt']} |")
w()
w("---")
w()

# Section 2
w("## 2. EXECUTION FLOWS")
w()
cur.execute("SELECT COUNT(*) as c, AVG(criticality) as ac, MAX(criticality) as mc, AVG(depth) as ad, AVG(node_count) as an, AVG(file_count) as af FROM flows")
fs = cur.fetchone()
w(f"**Total Flows:** {fs['c']} | **Avg Criticality:** {fs['ac']:.4f} | **Max Criticality:** {fs['mc']:.4f}  ")
w(f"**Avg Depth:** {fs['ad']:.1f} | **Avg Nodes/Flow:** {fs['an']:.1f} | **Avg Files/Flow:** {fs['af']:.1f}")
w()
w("### Top 30 Most Critical Flows")
w()
w("| # | Flow Name | Criticality | Depth | Nodes | Files | Entry Point |")
w("|---|-----------|-------------|-------|-------|-------|-------------|")
cur.execute("SELECT f.id, f.name, f.depth, f.node_count, f.file_count, f.criticality, fs.entry_point FROM flows f LEFT JOIN flow_snapshots fs ON f.id = fs.flow_id ORDER BY f.criticality DESC LIMIT 30")
for r in cur.fetchall():
    ep = r['entry_point'] or 'N/A'
    ep = ep.replace('E:\\vmtest\\kerneltest1\\', '')
    if len(ep) > 55:
        ep = '...' + ep[-52:]
    w(f"| {r['id']} | {r['name']} | {r['criticality']:.4f} | {r['depth']} | {r['node_count']} | {r['file_count']} | {ep} |")
w()
w("### Critical Findings")
w()
w("- **Shell dominates:** Shell.run, Shell.handle_command, and Shell.handle_pipe are among the most critical and largest flows, spanning 25-28 files and 200-300 nodes.")
w("- **Syscall shim fan-out:** All shim_* functions share identical criticality (0.7137) and reach 191 nodes across 24 files through the syscall handler.")
w("- **Network stack deeply integrated:** 	cp_connect and dns_resolve touch 194-195 nodes across 24 files.")
w("- **AI shell is a separate critical path:** 
un_shell in ai_shell.rs is a 6-depth flow with 57 nodes.")
w()
w("---")
w()

# Section 3
w("## 3. HUB NODES (Architectural Hotspots)")
w()
w("The most connected nodes, ranked by total edge count (in + out):")
w()
w("| Rank | Node | Kind | Language | Out | In | Total | File |")
w("|------|------|------|----------|-----|-----|-------|------|")
cur.execute("SELECT n.qualified_name, n.kind, n.file_path, n.language, (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as od, (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as id, (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name OR target_qualified = n.qualified_name) as td FROM nodes n ORDER BY td DESC LIMIT 20")
for i, r in enumerate(cur.fetchall(), 1):
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(rel) > 45: rel = '...' + rel[-42:]
    nm = r['qualified_name'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(nm) > 50: nm = '...' + nm[-47:]
    w(f"| {i} | {nm} | {r['kind']} | {r['language']} | {r['od']} | {r['id']} | **{r['td']}** | {rel} |")
w()
w("### Critical Kernel Hub Nodes")
w()
w("| Node | Why Critical |")
w("|------|-------------|")
w("| early_print (628 total) | Called by virtually every kernel component; 572 callers make it the most depended-upon function. |")
w("| Color.rgb (587 total) | Pure data constructor with 587 callers -- all GUI/drawing code depends on it. |")
w("| Shell.handle_command (227 total) | Command dispatch hub -- 224 outgoing calls to every shell command. |")
w("| syscall_handler (225 total) | Central syscall dispatch -- 178 outgoing calls, 47 callers. |")
w("| shell.rs (440+ combined) | Contains 3 hub nodes with combined 667 connections. |")
w()
w("---")
w()

# Section 4
w("## 4. BRIDGE NODES (Architectural Chokepoints)")
w()
w("Bridge nodes have high in-degree AND out-degree, acting as intermediaries.")
w()
w("| Rank | Node | Language | Out | In | Min(in,out) | File |")
w("|------|------|----------|-----|-----|-------------|------|")
cur.execute("SELECT n.qualified_name, n.file_path, n.language, (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as od, (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as id, MIN((SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name),(SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name)) as md FROM nodes n WHERE n.kind = 'Function' ORDER BY md DESC LIMIT 20")
for i, r in enumerate(cur.fetchall(), 1):
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(rel) > 40: rel = '...' + rel[-37:]
    nm = r['qualified_name'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(nm) > 40: nm = '...' + nm[-37:]
    w(f"| {i} | {nm} | {r['language']} | {r['od']} | {r['id']} | {r['md']} | {rel} |")
w()
w("### Critical Chokepoints Analysis")
w()
w("1. **AiBatchScheduler dominates:** 6 of top 17 bridge nodes are in scheduler_ai.rs.")
w("2. **early_print chokepoint:** 572 callers depend on it -- serial I/O bug blinds entire kernel.")
w("3. **syscall_handler bridges kernel/userspace:** Single gateway with 178 outgoing calls.")
w("4. **Heap allocators:** kmalloc/kfree are bottleneck nodes for all dynamic allocation.")
w("5. **GPU framebuffer:** set_pixel bridges compositor to hardware framebuffer.")
w()
w("---")
w()

# Section 5
w("## 5. KNOWLEDGE GAPS")
w()
w("### 5.1 Test Coverage Crisis")
w()
cur.execute("SELECT test_coverage, COUNT(*) as cnt FROM risk_index GROUP BY test_coverage ORDER BY cnt DESC")
cov = {r['test_coverage']: r['cnt'] for r in cur.fetchall()}
tc = sum(cov.values())
tested = cov.get('tested', 0)
pct = (tested / tc * 100) if tc > 0 else 0
w("| Coverage Status | Node Count |")
w("|----------------|------------|")
for k, v in cov.items():
    w(f"| **{k}** | {v} |")
w(f"| **Test Coverage Ratio** | **{pct:.2f}%** |")
w()
w(f"**This is the single most critical finding.** Only {tested} out of {tc} indexed nodes have test relationships. **{100-pct:.2f}% of the codebase is untested.**")
w()

w("### 5.2 Test Distribution (by file)")
w()
w("| File | Test Relationships |")
w("|------|-------------------|")
cur.execute("SELECT n.file_path, n.language, COUNT(*) as cnt FROM edges e JOIN nodes n ON e.source_qualified = n.qualified_name OR e.target_qualified = n.qualified_name WHERE e.kind = 'TESTED_BY' GROUP BY n.file_path, n.language ORDER BY cnt DESC LIMIT 15")
for r in cur.fetchall():
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    w(f"| {rel} | {r['cnt']} |")
w()

w("### 5.3 High-Risk Untested Kernel Nodes")
w()
w("| Node | Risk Score | Callers | File |")
w("|------|-----------|---------|------|")
cur.execute("SELECT ri.qualified_name, ri.risk_score, ri.caller_count, n.file_path FROM risk_index ri JOIN nodes n ON ri.node_id = n.id WHERE n.language = 'rust' AND n.file_path LIKE '%/src/%' ORDER BY ri.risk_score DESC LIMIT 15")
for r in cur.fetchall():
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    nm = r['qualified_name'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(nm) > 50: nm = '...' + nm[-47:]
    w(f"| {nm} | {r['risk_score']:.2f} | {r['caller_count']} | {rel} |")
w()

w("### 5.4 Security-Relevant Nodes")
w()
w("| Node | Risk Score | File |")
w("|------|-----------|------|")
cur.execute("SELECT ri.qualified_name, ri.risk_score, n.file_path FROM risk_index ri JOIN nodes n ON ri.node_id = n.id WHERE ri.security_relevant = 1 ORDER BY ri.risk_score DESC LIMIT 10")
for r in cur.fetchall():
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    nm = r['qualified_name'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(nm) > 50: nm = '...' + nm[-47:]
    w(f"| {nm} | {r['risk_score']:.2f} | {rel} |")
w()

w("### 5.5 Isolated Files (No Dependencies)")
w()
cur.execute("SELECT n.file_path, n.language FROM nodes n WHERE n.kind = 'File' AND NOT EXISTS (SELECT 1 FROM edges WHERE source_qualified = n.file_path OR target_qualified = n.file_path) LIMIT 20")
iso = cur.fetchall()
w(f"{len(iso)} files have zero graph edges:")
w()
for r in iso:
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    w(f"- {rel} ({r['language']})")
w()
w("---")
w()

# Section 6
w("## 6. SURPRISING CONNECTIONS")
w()
w("### 6.1 Cross-Language Edges")
w()
cur.execute("SELECT n1.language as sl, n2.language as tl, COUNT(*) as c FROM edges e JOIN nodes n1 ON e.source_qualified = n1.qualified_name JOIN nodes n2 ON e.target_qualified = n2.qualified_name WHERE n1.language != n2.language GROUP BY n1.language, n2.language ORDER BY c DESC")
cross = cur.fetchall()
if cross:
    w("| Source Lang | Target Lang | Edge Count |")
    w("|-------------|-------------|------------|")
    for r in cross:
        w(f"| {r['sl']} | {r['tl']} | {r['c']} |")
else:
    w("No cross-language edges at function level -- clean boundaries.")
w()

w("### 6.2 IMPLEMENTS Edges (Trait Implementations)")
w()
w("| Implementor | Trait | File |")
w("|-------------|-------|------|")
cur.execute("SELECT e.source_qualified, e.target_qualified, e.file_path FROM edges e WHERE e.kind = 'IMPLEMENTS'")
for r in cur.fetchall():
    src = r['source_qualified'].replace('E:\\vmtest\\kerneltest1\\', '').split('::')[-1]
    tgt = r['target_qualified'].replace('E:\\vmtest\\kerneltest1\\', '').split('::')[-1]
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    w(f"| {src} | {tgt} | {rel} |")
w()

w("### 6.3 INHERITS Edges")
w()
cur.execute("SELECT e.source_qualified, e.target_qualified FROM edges e WHERE e.kind = 'INHERITS'")
for r in cur.fetchall():
    src = r['source_qualified'].replace('E:\\vmtest\\kerneltest1\\', '')
    tgt = r['target_qualified'].replace('E:\\vmtest\\kerneltest1\\', '')
    w(f"- {src} inherits {tgt}")
w()

w("### 6.4 Kernel Cross-Module Connections (Top 20)")
w()
w("| Source File | Target File | Calls |")
w("|-------------|-------------|-------|")
cur.execute("SELECT n1.file_path as s, n2.file_path as t, COUNT(*) as c FROM edges e JOIN nodes n1 ON e.source_qualified = n1.qualified_name JOIN nodes n2 ON e.target_qualified = n2.qualified_name WHERE e.kind = 'CALLS' AND n1.language = 'rust' AND n2.language = 'rust' AND n1.file_path != n2.file_path AND n1.file_path LIKE '%/src/%' AND n2.file_path LIKE '%/src/%' GROUP BY n1.file_path, n2.file_path ORDER BY c DESC LIMIT 20")
for r in cur.fetchall():
    s = r['s'].replace('E:\\vmtest\\kerneltest1\\', '')
    t = r['t'].replace('E:\\vmtest\\kerneltest1\\', '')
    w(f"| {s} | {t} | {r['c']} |")
w()
w("---")
w()

# Section 7
w("## 7. COMMUNITIES")
w()
cur.execute("SELECT COUNT(*) as c FROM communities")
w(f"**Total Communities:** {cur.fetchone()['c']}")
w()
w("### All Communities (by size)")
w()
w("| # | Name | Size | Cohesion | Language | Key Symbols |")
w("|---|------|------|----------|----------|-------------|")
cur.execute("SELECT c.id, c.name, c.cohesion, c.size, c.dominant_language, cs.key_symbols FROM communities c LEFT JOIN community_summaries cs ON c.id = cs.community_id WHERE c.size > 1 ORDER BY c.size DESC")
for r in cur.fetchall():
    ks = r['key_symbols'] or 'N/A'
    if len(ks) > 65: ks = ks[:62] + '...'
    w(f"| {r['id']} | {r['name']} | {r['size']} | {r['cohesion']:.4f} | {r['dominant_language']} | {ks} |")
w()
w("### Community Analysis")
w()
w("1. **Three dominant communities** account for ~92% of all nodes:")
w("   - **efi-efi** (Limine, C, 2,485 nodes) -- low cohesion (0.18)")
w("   - **kernel-stub** (src/, Rust, 2,195 nodes) -- moderate cohesion (0.47)")
w("   - **ui-context** (TeraX, TSX, 684 nodes) -- low cohesion (0.20)")
w("2. **Kernel has highest cohesion** (0.4690) among major communities")
w("3. **33 smaller communities** are standalone Python/Bash utilities -- tooling sprawl")
w()
w("---")
w()

# Section 8
w("## 8. LARGE FUNCTIONS")
w()
w("### Function Size Distribution")
w()
w("| Size Bucket | Count |")
w("|-------------|-------|")
cur.execute("SELECT CASE WHEN (line_end - line_start + 1) < 10 THEN '1-9' WHEN (line_end - line_start + 1) < 30 THEN '10-29' WHEN (line_end - line_start + 1) < 50 THEN '30-49' WHEN (line_end - line_start + 1) < 100 THEN '50-99' WHEN (line_end - line_start + 1) < 200 THEN '100-199' ELSE '200+' END as b, COUNT(*) as c FROM nodes WHERE kind = 'Function' GROUP BY b ORDER BY MIN(line_end - line_start + 1)")
for r in cur.fetchall():
    w(f"| {r['b']} lines | {r['c']} |")
w()

w("### Top 30 Largest Functions")
w()
w("| Rank | Function | Lines | Language | Out | In | File |")
w("|------|----------|-------|----------|-----|-----|------|")
cur.execute("SELECT n.qualified_name, n.file_path, n.language, (n.line_end - n.line_start + 1) as lc, (SELECT COUNT(*) FROM edges WHERE source_qualified = n.qualified_name) as od, (SELECT COUNT(*) FROM edges WHERE target_qualified = n.qualified_name) as id FROM nodes n WHERE n.kind = 'Function' AND (n.line_end - n.line_start + 1) >= 30 ORDER BY (n.line_end - n.line_start + 1) DESC LIMIT 30")
for i, r in enumerate(cur.fetchall(), 1):
    nm = r['qualified_name'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(nm) > 40: nm = '...' + nm[-37:]
    rel = r['file_path'].replace('E:\\vmtest\\kerneltest1\\', '')
    if len(rel) > 40: rel = '...' + rel[-37:]
    w(f"| {i} | {nm} | **{r['lc']}** | {r['language']} | {r['od']} | {r['id']} | {rel} |")
w()
w("### Oversized Function Analysis")
w()
w("1. **syscall_handler (423 lines, 178 out):** Largest Rust function; massive switch-case dispatch. Decompose into per-syscall handlers.")
w("2. **Shell.handle_command (393 lines, 224 out):** Monolithic match. Extract each command into separate module.")
w("3. **kernel_main (304 lines, 136 out):** Decompose into named initialization phases.")
w("4. **isr_dispatch (286 lines, 116 out):** Split by interrupt vector for maintainability.")
w("5. **do_fork (203 lines, 62 out):** Complex but manageable; deep dependency on memory/scheduler/context.")
w()
w("---")
w()

# Critical Findings
w("## CRITICAL ARCHITECTURAL FINDINGS")
w()
w("### 1. TEST COVERAGE EMERGENCY")
w(f"- **{100-pct:.2f}% of the codebase is untested** ({cov.get('untested',0)} untested vs {cov.get('tested',0)} tested)")
w("- Security-critical functions (ind_secret, ind_session) risk score 0.85, zero tests")
w("- Only scheduler_ai.rs (313 test relationships) has meaningful coverage")
w()
w("### 2. GOD FUNCTIONS")
w("- 675 functions exceed 30 lines (18% of all functions)")
w("- 32 functions exceed 200 lines")
w("- syscall_handler (423), handle_command (393), kernel_main (304) most concerning")
w()
w("### 3. SINGLE POINTS OF FAILURE")
w("- early_print called by 572 functions -- serial I/O bug blinds entire kernel")
w("- syscall_handler sole kernel/userspace gateway (178 outgoing calls)")
w("- kmalloc/kfree only heap allocators, no fallback")
w()
w("### 4. SCHEDULER COMPLEXITY")
w("- AiBatchScheduler accounts for 6 of top 17 bridge nodes")
w("- Tight gang scheduling coupling could propagate failures")
w()
w("### 5. TOOLING SPRAWL")
w("- 33 of 36 communities are small Python/Bash utilities (2-26 nodes)")
w("- ~93 Python files at root serve as one-off scripts")
w("- Consider consolidating into 	ools/ or scripts/")
w()
w("### 6. THREE-SYSTEM ARCHITECTURE")
w("- Three distinct systems (kernel, bootloader, terminal UI) in one repo")
w("- No cross-system edges -- clean boundaries")
w("- Shared patterns (secrets management) could create hidden coupling")
w()
w("---")
w()
w("*Report generated by codebase graph analysis against .code-review-graph/graph.db (635 files, 6,153 nodes, 35,401 edges).*")

# Write report
out = r"E:\vmtest\kerneltest1\docs\compose\reports\full-codebase-analysis.md"
os.makedirs(os.path.dirname(out), exist_ok=True)
with open(out, 'w', encoding='utf-8') as f:
    f.write('\n'.join(L))
print(f"Report written: {out}")
print(f"Lines: {len(L)}, Size: {os.path.getsize(out)} bytes")
conn.close()