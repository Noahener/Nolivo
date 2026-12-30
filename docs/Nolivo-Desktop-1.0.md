# Nolivo Desktop 1.0

## Product Development Roadmap

**Document:** `Nolivo-Desktop-1.0.md`\
**Target:** Nolivo Desktop 1.0\
**Status:** Approved roadmap baseline\
**Scope:** Desktop application only\
**Principles:** Local-first · Offline-first · Privacy-first · User-owned
data

------------------------------------------------------------------------

## 1. Product Vision

Nolivo is a personal digital archive for a person's life, knowledge,
notes, and saved digital content.

It brings together journaling, general-purpose notes, web pages,
documents, media, and personal references in one private, searchable,
interconnected archive.

**Tagline:** *Your Life. Your Knowledge. Your Archive.*

Nolivo Desktop 1.0 must be useful offline and must not depend on an AI
model. Memory Intelligence will use deterministic, explainable, non-AI
methods.

## 2. Roadmap Rules

1.  **P0 --- Stabilization is a prerequisite, not part of this
    roadmap.** Complete and verify P0 before P1.
2.  Each phase P1--P7 is designed as one scoped AI implementation
    task/prompt. The agent must inspect the repository and current
    documentation before changing code.
3.  Execute phases in order. Do not silently skip dependencies.
4.  A phase is complete only when its acceptance criteria pass, relevant
    tests pass, documentation is updated, and remaining risks are
    reported.
5.  Preserve existing user data. Every database or storage migration
    needs a migration plan, backup/recovery strategy, and tests.
6.  Avoid broad rewrites and unrelated redesigns.
7.  Never claim a platform was verified unless tests were actually run
    on it.
8.  Core functionality must remain useful offline.
9.  No AI model, cloud AI service, telemetry, or mandatory account is
    required for Desktop 1.0.
10. If a phase cannot safely be completed as scoped, report the blocker
    and propose a safe subdivision rather than improvising.

## 3. Approved Product Decisions

### 3.1 Separate Notes and Journal

Notes and Journal have distinct product experiences and logical
organization.

-   **Journal:** dated personal entries, daily writing, and
    timeline-oriented reflection.
-   **Notes:** general-purpose writing such as study notes, technical
    notes, project notes, and references.
-   They may share infrastructure (search, tags, relations, attachments,
    editor components, and storage services), but must not become one
    indistinguishable workflow.

### 3.2 Full Web Archive

Web capture should preserve as much of the original page as is
technically and legally feasible---not merely a bookmark or clean
article text.

Preserve relevant HTML structure, styling, images, fonts, metadata,
links, and required static resources where possible. Also provide a
readable Reader View fallback.

A perfect copy of every website cannot be guaranteed. Dynamic
applications, authenticated pages, DRM, remote services, scripts,
cross-origin restrictions, and site policies may limit capture.
Communicate limitations clearly.

### 3.3 Default Encryption

Encryption is a default security property, not an optional feature users
must discover and enable.

Define a secure and usable key lifecycle: first-run setup, key storage,
unlock behavior, recovery, backup, migration, and failure handling. Use
established cryptographic libraries and platform security facilities; do
not invent custom cryptography.

Lost encryption keys may make data unrecoverable. Explain this clearly
and provide a carefully designed recovery mechanism without promising
recovery where it is technically impossible.

### 3.4 No AI Dependency

Desktop 1.0 Memory Intelligence must work without local or cloud AI. Use
rules, metadata, tags, typed relations, full-text search, timestamps,
and explainable heuristics. AI may be evaluated separately in the future
but is not a 1.0 requirement.

------------------------------------------------------------------------

# 4. Implementation Phases

## P1 --- Security Architecture & Default Encryption

**Objective:** Establish the security and encryption foundation before
expanding archive storage.

### Scope

-   Create a concise threat model covering local data, database files,
    attachments, temporary files, backups, exports, and key material.
-   Define what is encrypted at rest and what is intentionally excluded,
    with reasons.
-   Implement default encryption using established cryptographic
    components.
-   Define key derivation, key storage, unlock, lock, timeout, and
    recovery behavior.
-   Use OS secure storage/keychain facilities where available, with a
    documented fallback.
-   Protect database contents and sensitive local files according to the
    threat model.
-   Define key handling for backup, restore, export, import, and
    migration.
-   Ensure temporary files, logs, crash reports, caches, and errors do
    not unintentionally expose sensitive content.
-   Design a safe migration path from the existing P0 archive.
-   Provide clear first-run and recovery UX, including warnings about
    unrecoverable key loss.
-   Document security assumptions and limitations.

### Acceptance Criteria

-   New user archives are encrypted by default.
-   Existing P0 data can be migrated without data loss, with a verified
    backup/recovery path.
-   The app can close, reopen, unlock, and access the archive reliably.
-   Incorrect credentials and unavailable/corrupt key material produce
    safe, understandable errors.
-   Secret keys and plaintext sensitive content are not written to logs.
-   Tests cover encryption/decryption, wrong credentials, corruption,
    interrupted migration, recovery behavior, and backup/restore
    interactions.
-   Security design and operational limitations are documented.

### Out of Scope

Cloud sync, remote key management, AI features, and claims of formal
certification or penetration testing unless actually performed.

------------------------------------------------------------------------

## P2 --- Data Ownership, Import/Export & Attachment Foundation

**Objective:** Make the archive portable, recoverable, and ready to hold
user-owned files.

### Scope

-   Design a documented export format understandable outside the
    internal database implementation.
-   Export and import Journal entries, Notes, metadata, tags, relations,
    and supported archive records.
-   Define encrypted archive packages and user-requested portable
    exports. Never silently create plaintext exports.
-   Implement import validation, conflict handling, duplicate handling,
    and useful errors.
-   Establish shared attachment/file-storage infrastructure.
-   Support attaching local files, including images, PDFs, and general
    documents.
-   Store file metadata and stable references; avoid fragile
    absolute-path-only references.
-   Validate files where appropriate and handle missing/corrupted files
    safely.
-   Integrate attachments with backup, restore, export, and import.
-   Add integrity checks and safe orphan-file detection/cleanup.
-   Preserve compatibility with P0 data and P1 encryption.

### Acceptance Criteria

-   An archive can be exported and imported into a clean installation
    without silent loss of supported content.
-   Round-trip tests cover records, metadata, relations, and
    attachments.
-   Invalid or malformed import data is rejected safely.
-   Interrupted import/restore does not leave the original archive
    unusable.
-   Backup and restore preserve attachments and their relationships.
-   Export clearly communicates whether the package is encrypted or
    plaintext.
-   Format and migration documentation is updated.

------------------------------------------------------------------------

## P3 --- Writing Experience: Separate Journal & Notes

**Objective:** Deliver a polished writing experience for journaling and
general-purpose notes.

### Journal

-   Refine Journal browsing and writing.
-   Preserve dated entries and Timeline integration.
-   Improve drafts, editing, and reliable auto-save.
-   Make creating and revisiting dated entries straightforward.

### Notes

-   Introduce a distinct Notes area and workflow.
-   Support general-purpose notes not inherently tied to a journal date.
-   Support practical organization for study, technical, project, and
    reference notes.
-   Keep Notes logically separate from Journal while reusing appropriate
    shared infrastructure.

### Shared Writing Capabilities

-   Implement or complete a capable Markdown editor.
-   Support common Markdown structures and editing affordances.
-   Provide reliable draft handling and save-state feedback.
-   Add/refine in-app Quick Capture.
-   Establish a maintainable foundation for future system-wide capture,
    but do not claim OS-wide integration unless implemented and tested
    on target platforms.
-   Reuse search, tags, relations, attachments, and internal linking
    where appropriate.
-   Ensure Arabic, RTL, and English writing remain usable.

### Acceptance Criteria

-   Journal and Notes have distinct navigation and clear workflows.
-   Users can create, edit, save, reopen, and delete/restore supported
    content without data loss.
-   Markdown round-trips correctly through storage and export/import.
-   Drafts and auto-save behave predictably, including close/reopen.
-   Quick Capture is fast and does not require navigating multiple
    screens.
-   Keyboard navigation, focus, empty states, errors, and save status
    are handled.
-   Existing Journal behavior remains intact.

------------------------------------------------------------------------

## P4 --- Full Web Archive & Offline Reading

**Objective:** Capture web pages into the archive and revisit them
offline.

### Scope

-   Accept a page URL and capture it when network access and site
    behavior permit.
-   Preserve as much as feasible:
    -   HTML structure and semantic content.
    -   CSS and layout resources.
    -   Images and permitted static assets.
    -   Fonts where legally and technically appropriate.
    -   Page title and available author/publisher metadata.
    -   Original URL and capture timestamp.
    -   Links and useful source references.
-   Store captured resources locally with safe, stable references.
-   Provide an **Archived Page** view that renders the saved copy
    without requiring the live website.
-   Provide a **Reader View** fallback for readability and incomplete
    full-page captures.
-   Handle relative URLs and local asset references safely.
-   Show capture progress, success, partial success, and failure states.
-   Explain missing resources and unsupported page behavior.
-   Allow recapture/update while preserving or clearly replacing prior
    saved versions.
-   Treat captured web content as untrusted. Prevent it from accessing
    local files or privileged application APIs.
-   Respect copyright, access controls, site terms, and technical
    restrictions. Do not bypass DRM, paywalls, authentication, or other
    access controls.
-   Include captured pages and assets in backup, restore, export,
    import, and encryption.

### Acceptance Criteria

-   A supported static/documentation page can be captured and read
    offline after disconnecting the network.
-   Archived views load local resources rather than silently relying on
    the live source.
-   Reader View remains available when full-page fidelity is incomplete.
-   Unsupported or partially captured pages are clearly identified.
-   Archived content is appropriately sandboxed/sanitized.
-   Storage usage is manageable and deletion removes associated
    resources safely.
-   Tests cover successful/partial capture, unavailable URLs, broken
    resources, unsafe content handling, and backup/restore.

### Limitations

A universal, pixel-perfect offline clone of every website is not a
realistic guarantee. Dynamic sites, authenticated sessions, DRM,
streaming content, remote APIs, and site restrictions may prevent
complete capture. Fail safely and explain limitations.

------------------------------------------------------------------------

## P5 --- Digital Library & Media Management

**Objective:** Provide a practical local library for documents and
media, connected to the rest of the archive.

### Scope

-   Build a Library experience for saved documents and media.
-   Support common formats where feasible:
    -   PDF and EPUB.
    -   Images.
    -   Audio files.
    -   Video files.
    -   General documents as stored attachments, even when in-app
        preview is unavailable.
-   Provide metadata such as title, file type, size, source, date added,
    and descriptive fields.
-   Provide in-app preview/readers where practical; otherwise use a safe
    open-with-system-app fallback.
-   Support local media playback for formats that can be handled
    reliably.
-   Support user-authorized imports from local files.
-   Support permitted downloads/capture from supported sources; do not
    promise universal downloading from arbitrary websites or platforms.
-   For services such as YouTube, support saving links and available
    metadata, and transcripts where available and permitted. Do not
    assume direct video-file downloading is universally available or
    permitted.
-   Connect library items to Journal entries, Notes, web archives, tags,
    and typed relations.
-   Provide storage management, missing-file handling, and safe
    deletion.
-   Include library content in encrypted storage, backup/restore, and
    user-controlled export/import.

### Acceptance Criteria

-   Users can import, organize, find, open, and relate supported
    documents and media.
-   Unsupported preview formats remain safely stored and can be opened
    externally where possible.
-   Library items participate in search and archive workflows.
-   File integrity and missing-file states are visible.
-   Backup, restore, export, and import preserve supported library
    content.
-   Large files do not freeze the UI; long operations provide progress
    and safe cancellation.

------------------------------------------------------------------------

## P6 --- Rule-Based Memory Intelligence

**Objective:** Deliver useful, explainable resurfacing and discovery
without requiring any AI model.

### Scope

-   Improve **On This Day** using dated Journal content and relevant
    archive records where appropriate.
-   Improve **Related from the Past** using metadata, tags, typed
    relations, and full-text signals.
-   Implement **Forgotten but Relevant** using last-opened/last-reviewed
    tracking and relevance signals.
-   Implement contextual resurfacing based on available in-app context:
    current item, shared tags, relations, keywords, and recent activity.
-   Add topic/keyword discovery using deterministic methods; do not
    describe it as semantic AI understanding.
-   Define transparent ranking signals and avoid opaque recommendations.
-   Explain why each item is suggested.
-   Add controls to dismiss, hide, snooze, and undo where appropriate.
-   Avoid repetitive, noisy, guilt-inducing, or streak-based mechanics.
-   Track interaction history to avoid repeatedly resurfacing dismissed
    content.
-   Ensure resurfacing works locally and offline.
-   Keep performance predictable for large archives.

### Possible Ranking Signals

-   Direct typed relations.
-   Shared tags.
-   Full-text keyword overlap.
-   Content type and source.
-   Creation and modification dates.
-   Last-opened or last-reviewed time.
-   Shared project/topic metadata.
-   User feedback such as dismiss or snooze.

### Acceptance Criteria

-   Core Memory Intelligence works with AI disabled or absent.
-   Every recommendation has a human-readable reason.
-   Users can dismiss/snooze suggestions and undo supported actions.
-   Relevance rules are documented and tested against representative
    archive data.
-   No recommendation silently edits, deletes, or changes user content.
-   The system avoids excessive duplicate resurfacing.
-   Search and resurfacing remain responsive on a realistically sized
    local archive.
-   Quality limitations are documented; do not claim semantic
    understanding from keyword matching.

------------------------------------------------------------------------

## P7 --- Final Security Validation, Quality & Desktop 1.0 Release

**Objective:** Integrate all phases, verify the complete desktop
product, and prepare the 1.0 release.

### Security & Data Safety

-   Review encryption and key-management implementation.
-   Review local file handling, archived web-content isolation, import
    validation, temporary files, logs, and backups.
-   Test migration from P0 through all supported schema/storage
    versions.
-   Test backup and restore with encrypted databases, attachments, web
    archives, and library media.
-   Verify user-controlled exports behave as documented.
-   Document known security limitations and recovery responsibilities.

### Quality & Compatibility

-   Establish/run CI for relevant automated checks.
-   Run frontend tests, Rust tests, type checks, linting, and production
    builds.
-   Add/maintain reproducible desktop integration or end-to-end tests.
-   Validate Windows and macOS on actual supported environments; do not
    mark a platform verified without running tests there.
-   Review Arabic, RTL, mixed-direction text, and English.
-   Review keyboard navigation, accessibility, focus behavior, and
    reduced motion.
-   Test high-DPI and window resizing.
-   Test startup, memory usage, large archives, large attachments, and
    long-running operations.
-   Test offline operation and graceful behavior when network-dependent
    capture is unavailable.

### Release Engineering

-   Prepare installers and packaging for supported desktop platforms.
-   Define application versioning and release notes.
-   Define an update strategy appropriate to the distribution model.
-   Complete user documentation for capture, Notes, Journal, Library,
    encryption, recovery, backup, and export/import.
-   Provide clear first-run, onboarding, empty, error, and recovery
    experiences.
-   Remove development-only behavior and verify production
    configuration.
-   Complete final regression testing and release checklist.

### Acceptance Criteria --- Desktop 1.0 Exit Gate

Nolivo Desktop 1.0 is complete only when:

-   P1--P6 acceptance criteria are met, or documented exceptions are
    explicitly approved.
-   Users can create/manage Journal entries and separate general Notes.
-   Users can capture supported web pages and read saved copies offline.
-   Users can manage supported documents and media in the Library.
-   Search, tags, relations, Timeline, and rule-based Memory
    Intelligence work together.
-   Encryption is enabled by default and its key lifecycle/recovery
    behavior is documented and tested.
-   Backup, restore, export, and import preserve supported user data.
-   No known critical data-loss or security defect remains unresolved.
-   Automated checks and regression tests pass.
-   Every claimed supported platform has actually been tested.
-   Installers, release notes, and user documentation are ready.
-   Remaining limitations are documented honestly.

**When P7 passes its exit gate, Nolivo Desktop 1.0 is complete.**
Mobile, cloud services, sync, AI, and other future capabilities are not
required to declare Desktop 1.0 complete.

------------------------------------------------------------------------

# 5. Future Roadmap — Beyond Desktop 1.0

The following capabilities are intentionally outside the Desktop 1.0 release. They represent possible future directions and must be evaluated independently based on user needs, technical feasibility, privacy, and maintenance costs.

The core principle remains unchanged: Nolivo must remain a fully usable local-first application, even without an account, subscription, cloud service, or internet connection.

F1 — Mobile Application

Develop a mobile experience focused initially on fast capture and essential archive access.

Potential capabilities:

- Capture thoughts and journal entries quickly.
- Android and iOS share-sheet integration.
- Browse and create Notes and Journal entries.
- Access selected archive content.
- Secure local storage.
- Offline-first operation.
- A capture-first interface optimized for mobile usage.

The mobile application should reuse the existing data model and shared Rust core wherever practical.

F2 — Cross-Device Synchronization

Introduce optional synchronization between a user's devices.

Potential capabilities:

- Synchronize selected or complete archives across devices.
- End-to-end encrypted synchronization.
- Offline synchronization with conflict resolution.
- Device registration and management.
- Clear synchronization status and error handling.
- User-controlled synchronization settings.

Synchronization must never become a requirement for accessing the local archive.

F3 — Optional Account & Identity Architecture

Introduce an optional account and identity system only when there is a clear product need for services such as cross-device synchronization, device management, or cloud infrastructure.

An account must represent the user's identity across Nolivo services, not ownership of the user's local archive.

Architectural Principles

- Accounts are optional.
- Core local functionality must never require an account.
- Account credentials and archive encryption keys must remain separate.
- Account authentication must not grant the server access to encrypted archive contents.
- Creating an account must not require migrating the local archive to a server.
- Signing out must never delete, lock, or invalidate the local archive.
- Account service outages or discontinuation must not affect local archive access.
- Users must control which devices are associated with their account.
- Any future cloud data transfer must be explicit and user-controlled.
- End-to-end encryption must protect archive content whenever synchronization or cloud backup is introduced.

Security and Recovery Considerations

Account recovery and archive encryption-key recovery are two separate processes.

- Resetting an account password must never reset or bypass archive encryption keys.
- Losing account access must not automatically mean losing access to a locally available archive.
- Losing the encryption key may make encrypted archive data unrecoverable unless a separately designed recovery mechanism exists.
- Device revocation cannot guarantee deletion of data that was already copied or synchronized to a device.
- These limitations must be communicated clearly to users.

Desktop 1.0 Boundary

The Desktop 1.0 release must not implement:

- Login or signup screens.
- Account authentication or account backend.
- Mandatory online verification.
- Account-dependent archive access.
- Cloud synchronization or cloud backup implementation.

Desktop 1.0 should only avoid architectural decisions that unnecessarily prevent optional accounts and identity services in the future.

Do not introduce speculative networking layers, backend abstractions, or account-related complexity without a separately approved requirement.

F4 — Optional Cloud Services

Introduce optional cloud infrastructure only when justified by actual user needs.

Potential capabilities:

- Encrypted cloud backup.
- Synchronization infrastructure.
- Account-associated device management.
- Optional remote archive access where technically and securely justified.
- Transparent storage limits and operating costs.

Local-only usage must remain available without subscriptions or cloud dependencies.

Cloud services must never silently transmit private archive content.

F5 — Advanced Memory Intelligence & Optional AI Research

Explore more advanced ways to help users rediscover and understand their personal archive.

Potential capabilities:

- Local embeddings and semantic search.
- Optional local language models.
- AI-assisted summaries and information extraction.
- Suggested relations between archive items.
- Natural-language questions about the user's archive.
- Historical summaries and personal reflection tools.

All AI functionality must be optional and disabled by default where appropriate.

Requirements:

- Prefer local processing whenever practical.
- Clearly disclose hardware and resource requirements.
- Never transmit archive content without explicit user authorization.
- Provide references to the original archive items behind generated answers.
- Preserve deterministic, non-AI discovery features as a fully functional alternative.

F6 — Advanced Archive Capabilities

Expand Nolivo's preservation and archival capabilities.

Potential capabilities:

- Browser extensions and capture integrations.
- Improved web archive fidelity.
- Archive version history and comparison.
- OCR for scanned documents and images.
- Advanced media metadata extraction.
- Duplicate detection and storage optimization.
- Additional importers for external services and file formats.
- Improved source monitoring and user-controlled recapture policies.

Preservation must continue respecting copyright, platform terms, access restrictions, and user privacy.

F7 — Additional Platforms & Ecosystem

Explore a broader ecosystem around Nolivo when justified by user demand.

Potential capabilities:

- Additional desktop and mobile integrations.
- External application integrations.
- User-controlled automation.
- Extensible plugin architecture.
- Public or local APIs.
- Additional import and export integrations.

Extensions must not compromise the application's security, privacy, offline functionality, or data ownership principles.

---

Long-Term Product Commitment

Regardless of future expansion, Nolivo must preserve these guarantees:

1. Local ownership: Users retain access to their local archives independently of Nolivo's services.
2. Offline functionality: Core archival and organizational capabilities remain usable without an internet connection.
3. Privacy: Private archive content is never transmitted without explicit authorization.
4. Portability: Users can export their data in documented, portable formats.
5. Security: Encryption, recovery, and data integrity remain foundational requirements.
6. User control: Accounts, synchronization, AI, and cloud services remain optional.

Desktop 1.0 is a complete and useful local-first product on its own. Future services must extend its capabilities, never become prerequisites for its existence.

------------------------------------------------------------------------

# 6. Phase Tracking

Update this table as work progresses. Do not mark a phase complete
merely because code was written; use its acceptance criteria.

  -----------------------------------------------------------------------
  Phase                   Name                    Status
  ----------------------- ----------------------- -----------------------
  P0                      Stabilization           In progress / verify
                          (prerequisite; tracked  
                          separately)             

  P1                      Security Architecture & Done on Linux;
                          Default Encryption      platforms open

  P2                      Data Ownership,         Done on Linux;
                          Import/Export &         
                          Attachment Foundation   

  P3                      Writing Experience:     Done on Linux;
                          Separate Journal &      
                          Notes                   

  P4                      Full Web Archive &      Not started
                          Offline Reading         

  P5                      Digital Library & Media Not started
                          Management              

  P6                      Rule-Based Memory       Not started
                          Intelligence            

  P7                      Final Security          Not started
                          Validation, Quality &   
                          Desktop 1.0 Release     
  -----------------------------------------------------------------------

## 7. Standard Instructions for Every Implementation Prompt

When asking an AI coding agent to execute a phase, use the phase
identifier and this document as the source of truth.

The agent must:

1.  Read this roadmap and the repository's current implementation,
    status, and design documentation.
2.  Inspect the existing implementation before planning changes.
3.  Identify dependencies, affected modules, schema changes, migrations,
    and risks.
4.  Provide a concise implementation plan for the requested phase before
    broad changes.
5.  Implement only the requested phase and necessary fixes directly
    required by it.
6.  Preserve existing behavior and user data.
7.  Add/update tests for new behavior, failure cases, migrations, and
    regressions.
8.  Run relevant tests, type checks, linting, and production builds
    available in the environment.
9.  Never claim tests or platform validation that were not actually run.
10. Update implementation status, progress history, and relevant
    technical documentation.
11. Report completed work, files changed, tests and results,
    migration/data-safety considerations, known limitations, and
    unresolved risks.
12. Stop and request a decision if a requirement conflicts with the
    existing architecture or cannot be implemented safely within the
    phase.

**Phase completion is evidence-based:** acceptance criteria met, tests
passed, documentation updated, and remaining risks explicitly reported.

------------------------------------------------------------------------

**End of Nolivo Desktop 1.0 Roadmap**
