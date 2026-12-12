# AGENTS.md — Univertia

> Instructions for any code agent (Kimi Code or other) working on an Univertia repository.
> To be placed at the root of every repository. **Read in full before any development task.**
> This file is authoritative for cross-cutting rules; each project's master document is authoritative for its scope.
>
> (English translation of the French reference `AGENTS.md` v1.1.a — when they diverge, the French file wins.)

---

## 1. Context

Univertia is the central project: every repository is a sub-project of one ecosystem.
The **-tia** suffix of project names has a double meaning: **T**uring **I**ntelligent **A**rtificial and **T**uring **A**lan **I**nformatique — in both readings, a tribute to Alan Turing.

**Flagship: CK + COOP.**
- **CK (Center Kernel)**: a kernel with strict transactional memory management (request → verification → commit), anti-injection at near-native performance. Rust `no_std` + ASM x86_64.
- **COOP (Center Open Operation System)**: the complete OS built on CK. COOP is to CK what Fedora is to Linux.
- Vision: **"runs everywhere, all the time, with everything"** — a unified system in the spirit of HarmonyOS NEXT, but **open source (GPL-2.0)** and **unblockable**: no external restriction (sanctions, license withdrawal, kill-switch) must be able to prevent use, distribution or modification.

All other projects are **satellites**: they feed CK/COOP or prove building blocks upstream. Never treat them as higher priority than CK/COOP.

## 2. Absolute rules (non-negotiable)

### R1 — Allowed languages
Only: **Rust, Go, Lua/Luau, HTML, CSS, ASM**.
No other language without an explicit, dated decision by the user.

**Exception R1a (validated, Android/Androitia scope only)**:
- Code injected into the Android framework (LSPosed hooks, dex, Smali) is written in Java/Kotlin/Smali — ART only runs JVM bytecode.
- Native-layer hooks are written in **Rust**, never C/C++.
- Adopted third-party tools (KernelSU, Shizuku…) are used as-is, without rewriting, and stay optional.
- Eventually (~2-3 versions), critical third-party tools will be rewritten in R1 languages.

### R2 — Document versioning
- `v1.xx` = **verified** version; `v1.xx.a` = **unverified**.
- "Verified" means: **the user has read the document and validated its content**. The agent never promotes a `.a` version itself.
- When `xx` reaches 99 → `v2`, and so on.
- Every document produced by the agent is born as `.a`.

### Master documents
- One master document per project, versioned per R2.
- **The CK document is authoritative.** Part II of the COOP document is a copy of CK: any change is made in CK then re-synced into COOP — never the reverse.

### R3 — Living documents
- **PROJECT_CONTEXT.md** (repository root) = the agent's **reasoning journal**: hypotheses, alternatives discarded AND why, blockers, failed attempts, decisions made along the way, evidence (measurements, commands). Goal: another AI can take over the project without session memory. Maintained **at every lot**, dated; we append, we don't rewrite history; a correction is marked as such.
- **documentation/** = the project's **durable** documents: current state, contracts, formulas, enacted decisions, component registries. This is what is **kept** — without the reasoning mechanics, which live in PROJECT_CONTEXT.md. Versioned per R2 (born as `.a`).
- In one word: the **why** goes in PROJECT_CONTEXT.md, the **what is** goes in documentation/. Neither replaces the master document.

## 3. Project map

| Project | Role | Stack | Status |
|---|---|---|---|
| **CK** | Kernel | Rust `no_std` + ASM | Design (master doc v1.31) |
| **COOP** | OS on CK | Rust + ASM | Design (doc v1.1.a) |
| **Omnitia** | Typed PM / universal translator (fork of Omni), COOP userland base | Go + Rust | Phase 1: init switcher systemd↔dinit |
| **Islansia** | Wayland shell (island + dock + Color Engine) | Luau (.plm) + Rust/iced | Specified |
| **Androitia** | Honor MagicOS modding | Java/Kotlin (R1a) + native Rust | Active |
| **Sensotia** | Web project | HTML/CSS (+ WASM Rust/Go, JS undecided) | To discuss |
| **Organitia** | Organization app | — | **Done**; next: Organitia MCP |

Open question not to decide alone: browser web logic (strict WASM vs JS glue) → to decide with the user in the Sensotia discussion.

## 4. Development discipline

### CK/COOP principles to respect in code
- Everything is a **commit**: request → verification → commit. No invisible side effects.
- **Vertical-only** communication between modules; never peer-to-peer between siblings.
- No code injection/modification without a bounded, audited authorization commit.
- First-class audit journal: every sensitive action is traced.
- "We allow everything, we recommend the right thing": warn, never block silently.

### Per language
- **Rust**: `unsafe` isolated and justified in comments; clean `cargo clippy`; `no_std` for anything touching CK; unit tests on pure logic.
- **Go**: static binaries (`CGO_ENABLED=0`), no system dependency; clean `go vet`.
- **Luau**: strict typing (`--!strict`) when the context allows.
- **HTML/CSS**: semantic, accessible, no JS framework unless the Sensotia decision says so.

### Security and tests
- **Never test on a real machine** for Omnitia and anything touching init/storage: QEMU VM with snapshots only.
- Never a secret, token or password in clear in code, docs or commits.
- No `push --force`, no branch deletion without approval.
- **"Hostile eye"** review before any verified candidate version: actively hunt for flaws, not confirm that it works.

### AI-assisted development (assumed)
The user develops with agents. Therefore:
- Code readable by a human first: explicit names, comments on the *why*, not the *what*.
- Small, thematic commits, messages in French.
- When an architecture decision goes beyond the master document: **stop and ask**, do not improvise.

## 5. Agent tooling: skills, MCP, code mode

### Skills
- Reuse existing skills before coding from scratch (`SKILL.md` format: packaged instructions for agents).
- Any procedure repeated ≥ 3 times (QEMU build, COOP re-sync from CK, master document release…) deserves to be frozen as a skill — propose its creation to the user.

### MCP
Recommended servers per endeavor:
- **Always useful**: git, filesystem, sandboxed shell.
- **Rust/CK**: docs.rs / crates.io access to check APIs instead of inventing them.
- **Organitia**: the future Organitia MCP is the planned channel for agents (and Yoyo/Androitia) to modify the app's data.
- **GPU (the NVIDIA thing)**: if a project ever touches GPU profiling, passthrough or compute, NVIDIA publishes **Nsight AI skills** (Compute Sanitizer, Nsight Systems) and a **CUDA MCP server** — plug them in at that moment, not before.
- **Models**: watch **Nemotron 4** (NVIDIA's open-weights family designed for long-lived code agents, Super expected early 2027) as a local execution candidate, consistent with the "unblockable" goal.

### Code mode
For multi-tool or repetitive tasks, prefer **code mode**: write a script (in R1 languages, or the sandbox shell for tooling) that orchestrates calls — loops, `try/catch`, parallelism — instead of chaining tool calls one by one. More reliable, faster, less context consumed.

## 6. Definition of done

- [ ] Compliant with R1/R2 and the project's master document.
- [ ] Compiles and passes tests (VM if applicable).
- [ ] No secret, no unjournaled side effect.
- [ ] Master document updated in `.a` version if the design changed.
- [ ] PROJECT_CONTEXT.md (reasoning) and documentation/ (kept state) updated per R3.
- [ ] French summary of changes and open points.

*AGENTS.md v1.1.a — unverified, awaiting user review (rule R2).*
