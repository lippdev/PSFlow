# PSFlow

## Working with LippStack

Read the applicable skill’s SKILL.md and its referenced material before each step. Tell the user which skills you are using when you start. At delivery, distinguish what you ran from what you consulted. The reference catalog was reviewed at revision `3959e23`. On this machine the full sources live in `%LOCALAPPDATA%/PSFlow/skill-sources/`. On another machine, follow “Other agents” in the LippStack README. Local stack skills live in `lippstack/plugins/<plugin>/skills/<name>/SKILL.md`. Ponytail and PM have their own `skills/` directories. [LippStack](https://github.com/lippdev/lippstack)

## Interface and prototypes

- Keep HTML prototypes in the local, Git-ignored `prototypes/` folder. Validate the direction with the user before porting it to GPUI. PSFlow’s identity uses character-based ASCII art, including the PS5 and DualSense. Keep every bitrate option visible in the vertical selector.
- Use **prototype** to compare compositions, **hallmark** for identity, hierarchy, typography and density, and **unslop-ui** for labels, decorative elements and redundant text.
- Use **apple-design** for behavior. Opening the bitrate selector should move focus into it. Escape closes it and returns focus to the trigger. Connecting should give immediate feedback, including when the console takes time to respond. Respect reduced-motion preferences.
- Use **animate** for one transition, **choreograph** for coordinated transitions and **gestures** for direct manipulation. Use **remove-animations** on frequent actions, **review-animations** for review and **animation-performance** to measure UI smoothness. Measure the video pipeline separately.
- Use **break-ui** with an empty network, manual IP, long console name, rest mode, connection failure, a narrow window and keyboard navigation.

## Product and planning

- Use **incoming-request-advisor**, **problem-statement**, **jobs-to-be-done** and **discovery-process** to understand the need. Use **stakeholder-mapping** for decisions that affect different audiences.
- Use **brainstorming** for alternatives, **prd-development** for requirements and success criteria, and **prioritization-advisor** and **roadmap-planning** to order deliveries.
- Use **epic-hypothesis**, **epic-breakdown-advisor**, **user-story** and **user-story-splitting** to divide scope. **writing-plans** turns approved decisions into verifiable changes. Use **jira-stories** for authorized Jira creation.

## Implementation, verification and delivery

- Make a conventional commit after completing and verifying each requested update. Commit only the changes for that update.
- Use **ponytail** as the implementation baseline. Reuse the existing flow and choose the smallest change that covers the whole user journey, then verify it. Use **ponytail-review** for diffs, **ponytail-audit** for repository audits, **ponytail-debt** for recorded shortcuts, **ponytail-gain** for metrics and **ponytail-help** for modes.
- Use **investigate** for crashes, black screens or frame rate drops. Record conditions, hypothesis and evidence before changing the pipeline. Use **qa** to exercise real inputs, error states and regressions.
- Use **ship** for the delivery flow in the README. **release-notes** prepares release notes and **humanizer** reviews their wording while preserving the meaning. Follow the user’s request for external publication.
- The optional **video-editor-skills** package supports Resolve work such as cuts, audio, subtitles and demo export. Check its requirements and license when starting that work.
- The savvy-progress, stage-bar, done-ping, guardrails and where-line mods, the official hookify, claude-md-management, session-report and playwright plugins, and cc-plugin-you-should-know depend on the Claude Code host. In Codex, use the capabilities available for the requested work.
