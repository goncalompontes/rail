# Writing Style Guide

## Project and Seminar — ISEL Final Report

---

## 1. Tone

Formal academic register throughout. Not conversational, not casual, not chatty.

The text reads as if written by a competent professional addressing peers. No rhetorical questions ("What does this mean?"), no exclamation marks, no humor, no self-deprecation. Every sentence carries information or analysis.

Passion for the work shows through clarity of explanation and thoroughness of analysis, not through emphatic language. The writing stays measured and even.

Technical terminology is precise. When a standard term exists, use it. When introducing a new concept, define it before using it in subsequent argumentation.

---

## 2. Sentence Length

Vary sentence length naturally, but keep these ranges:

| Purpose | Typical length | Character |
|---------|---------------|-----------|
| Definitions | 15–20 words | Short, precise, self-contained |
| Explanations | 20–35 words | Moderate, one claim per sentence |
| Complex reasoning | 30–45 words | Multi-clause, but rare |

A string of sentences at the same length makes the text monotonous. Intersperse short sentences (for emphasis or transition) among moderate ones. Sentences longer than 50 words should be split.

Never assume a long sentence is more academic. It usually just makes the reader re-read.

---

## 3. Paragraph Length

Paragraphs are 3–8 sentences. Each paragraph develops exactly one idea.

- **What a paragraph contains**: a claim, its support (evidence, reasoning, example), and a concluding or transitional wrap.
- **How to break**: when the next sentence introduces a new idea, start a new paragraph.
- **What to avoid**: single-sentence paragraphs (dismissive), page-long blocks (dense, intimidating).

Paragraphs in the strongest reports feel self-contained. A reader can skim the first sentence of each paragraph and follow the argument.

---

## 4. Academic Voice

Three grammatical subjects are in use. Choose deliberately:

| Subject | When |
|---------|------|
| **"We"** | Project decisions, methodology choices, what the team did |
| **"The system" / "the application"** | What the software does, its behavior, its properties |
| **"This project"** | The overall endeavor, scope, contributions |

Example of all three in one chapter:

> We chose PostgreSQL for data persistence. The system stores user credentials and session data in separate schemas. This project focused on real-time rather than batch processing.

**Do not** switch between them in the same paragraph without reason. Once you establish a subject for a paragraph, stay with it.

---

## 5. Passive vs Active Voice

Both are used. The choice is not about correctness but about what to emphasize.

| Voice | Effect | When |
|-------|--------|------|
| Active, "we" subject | Emphasizes the agent | Decisions, choices, actions taken |
| Active, "system" subject | Emphasizes the system | Architecture, behavior, capabilities |
| Passive | Emphasizes the action, not the agent | Methodology, process, standard practices |

Examples of each:

> **Active "we"**: We selected Flutter over React Native because of its cross-platform compile targets.
> **Active "system"**: The authentication module verifies the JWT on every protected request.
> **Passive**: The benchmark was executed on an AWS EC2 instance with 8 vCPUs.

Passive voice is especially common in methodology descriptions and when the agent is obvious or irrelevant. Mix voices to shift emphasis naturally. A paragraph of pure passive reads as lifeless. A paragraph of pure "we" reads as self-centered.

---

## 6. When Figures Are Used

A figure is created at every architectural or conceptual boundary.

- When a new component is introduced → architecture diagram
- When a data model is described → ER diagram or schema diagram
- When a workflow is explained → flowchart or sequence diagram
- When the application is demonstrated → screenshot
- When results are presented → chart or graph
- When a concept is foundational → ontology or concept diagram
- When alternatives are compared → side-by-side illustration

The rule: if explaining it in words takes more than a paragraph, a figure probably helps. The figure does not replace the text. It complements it. Every figure is preceded by a sentence that tells the reader what to look for and followed by a sentence that interprets what the figure shows.

A chapter with zero figures reads as underdeveloped.

---

## 7. When Tables Are Used

Tables compress comparison data that would be tedious in prose.

Common uses in these reports:

- Technology comparison matrices (language, license, ecosystem, learning curve)
- Feature comparison across similar tools
- Functional and non-functional requirement lists
- Test results with multiple metrics
- API endpoint summaries (method, path, description)
- Data schema attribute definitions (field, type, description)

A table is the right choice when the reader would benefit from scanning across rows to compare values. If the data has only one dimension, use a list instead.

Tables are not decoration. Every table is preceded by a sentence announcing what it compares and followed by the conclusion drawn from that comparison.

---

## 8. How Algorithms Are Explained

Algorithms follow a three-part structure:

**Part 1 — Lead-in** (1–3 sentences)
What problem this algorithm solves and why it needed its own formulation.

**Part 2 — The algorithm block**
The `algorithm` environment with:
- `Dados:` (input parameters)
- `Resultado:` (output)
- Numbered steps describing the procedure

**Part 3 — Follow-up** (2–5 sentences)
Which steps are the key contributions, what the non-obvious parts do, any complexity notes. Do not restate the algorithm in prose. Instead, interpret it.

The algorithm block is a self-contained specification. The surrounding text is the explanation of why it exists and what matters about it.

---

## 9. How Code Snippets Are Introduced

Code listings are never dropped into the text without context. Every listing follows:

1. **Context** — What file or module this code belongs to, what problem it solves
2. **Purpose** — Why this snippet is worth showing (not boilerplate, not scaffolding)
3. **The listing** — Numbered `Listing X.Y`, monospaced
4. **Walk-through** — Which lines or sections are important, why they were implemented that way

Example pattern:

> The repository layer encapsulates database access. Listing 6.3 shows the implementation of the findByEmail method, which returns an Optional to handle missing users without exceptions.
>
> *[listing 6.3]*
>
> The query uses a named parameter to prevent SQL injection (line 4). The result is mapped to a domain object by the RowMapper defined in line 12.

The walk-through does not repeat what is obvious from reading the code. It highlights design decisions visible in the code.

---

## 10. How Chapters Transition

Each chapter opens with a sentence naming its subject and purpose:

> This chapter describes the system architecture and the rationale behind component decomposition.

The introduction chapter ends with a document roadmap:

> The remainder of this report is organized as follows. Chapter 2 reviews related work. Chapter 3 presents the requirements and architecture. Chapters 4 and 5 detail the backend and frontend implementation. Chapter 6 describes the evaluation methodology and results. Chapter 7 concludes the report and discusses future work.

Other chapters may end with a transition to the next, but this is not universal. Brief transitions strengthen the narrative without adding bulk:

> Having defined the requirements, the next chapter describes how they shaped the system architecture.

The opening sentence of each subsequent chapter may refer back:

> Based on the requirements established in Chapter 3, this chapter presents the system architecture.

---

## 11. How Conclusions Are Written

The conclusion chapter does not introduce new material. It closes what was opened.

**Structure of the conclusion chapter:**

1. **Opening synthesis** (1 paragraph)
   Restates what was built and why, in past tense. Synthesizes the arc of the report. Does not copy the abstract.

2. **Achievements / Conclusions** (2–4 paragraphs)
   Reviews each objective from the introduction and whether it was met. Summarizes key results. Reflects on what worked well. Concrete, not vague ("the system achieved sub-200ms response times under 500 concurrent users" not "the system performed well").

3. **Future work** (1–2 paragraphs)
   What was left undone, what could be improved, what directions are worth exploring. Shows awareness of limitations without undermining the work.

4. **Optional — Lessons learned or challenges faced**
   Some reports add a section on non-technical takeaways (teamwork, planning, tools). This is optional and should only appear if there is genuine insight.

The conclusion reads backward: it closes the loop with the introduction. The reader should feel that the questions raised in Chapter 1 have been answered.

---

## 12. Summary of Voice Decisions

| Situation | Recommended voice | Example |
|-----------|-------------------|---------|
| Stating a design decision | Active "we" | "We chose PostgreSQL for its JSONB support." |
| Describing what the software does | Active "the system" | "The system validates the token on each request." |
| Describing how something was built | Passive | "The backend was deployed as a Docker container." |
| Referencing the project as a whole | "This project" | "This project addresses the gap in..." |
| Drawing a conclusion | Active "we" or "this" | "These results show that..." / "We conclude that..." |
| Introducing a figure or table | Active, figure-subject | "Figure 4.2 illustrates the component hierarchy." |
| Stating what a chapter does | Active, chapter-subject | "This chapter describes the implementation..." |
