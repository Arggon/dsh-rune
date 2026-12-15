# Live prompt streaming — decision residue

Status: landed (parity row 11 Yes). Opt-in `capabilities.assistantStream` at initialize; closed frame union (start/chunk/end) over `session.assistant-stream`; provisional text renders plain (no markdown) before the Working row and is replaced by the committed message at settlement. Frames are transient — never persisted, never model-visible, never entering history replay/export. Retained bytes cap at 1 MiB across ≤512 blocks; an exact-replay chunk (index below next expected) is ignore-only, any other mismatch suppresses the attempt and a same-attempt start cannot resurrect it. Default-off must emit zero frames.

Backpressure: chunk frames ride the optional `tryNotify` seam on the transport peer — start, settlement, and end write unconditionally while chunks skip while blocked and resume after drain (`tryNotify skips droppable frames while blocked and resumes after drain`). Until flood measurement says otherwise, safety for a stalled UI rests on the droppable-chunk rule plus the reader thread draining into the event channel — not on a bounded server-side queue.

## Open risks (kept)

- Partial markdown: unclosed fences/tables in provisional text can flicker or reflow at settlement. Slice one reuses plain text for this reason; the quadratic-reparse cost of rendering growing text was never measured cheap.
- Mid-turn joins and session switching see no provisional text (no baseline snapshot exists in the SDK protocol; chunks failing the active-attempt check drop until settlement) — the main open design question.
- Tool-call deltas accumulate but never render: tool preparation stays invisible. Provisional tool state must never execute or dismiss anything; only the durable `tool/call` event may drive tool cards.
- Subagent streams widen the flood surface: process-wide opt-in delivers descendant frames the user is not viewing; client-side session-tree filtering and Rune's bridge drop scope delivery, but transport/queue cost should be counted by the flood wave.
- Reasoning visibility follows the route: routes withholding reasoning chunks produce text-only provisional blocks; no new disclosure policy is introduced.
