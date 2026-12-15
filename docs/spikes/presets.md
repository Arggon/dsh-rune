# Agent presets — decision residue

Status: landed (parity rows 92, 93, 94 all Yes).

Selection is explicit-only: unnamed new sessions keep the host-plane composition and record no preset. Mounting the default preset for unnamed sessions is unsafe — a composed-row gate measured the shipped `standard` preset declaring 29 enabled leaf rows, 28 already enabled in the SDK host plane under the same module specifiers (the remaining difference is `persona` vs the host-plane `system-prompt` row). A default mount would register those modules a second time inside preset scope beside the host-plane rows; whether preset-scope shadowing hides the host copies was unmeasured, so the gate does not assume it. Enabling default mounting needs a runtime smoke showing no duplicated tools, sections, or persona before any bundle change.

Named presets mount at creation and record `agentPreset` in the session header; the recorded preset mounts on resume; only a blank recorded session can be overridden (logged `agent-preset/selected`); the default persists through revision-fenced settings. Unknown, broken, or registry-free named requests create nothing.

Backpressure note shared with streaming: chunk delivery rides the optional `tryNotify` seam — droppable frames skip while blocked, start/settlement/end write unconditionally, and correctness rests on the droppable-chunk rule plus the reader thread draining into the event channel (see `streaming.md`).
